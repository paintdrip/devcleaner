use serde_json::Value;
use std::io::{Read, Write};

#[derive(Debug)]
pub struct Image {
    pub id: String,
    pub tags: Vec<String>,
    pub used: bool,
    pub shared: Option<u64>,
    pub unique: Option<u64>,
    pub references: Option<u64>,
}
pub struct Inventory {
    pub total: u64,
    pub images: Vec<Image>,
    pub cache: Vec<(String, u64, bool, bool)>,
}
pub type Result<T> = std::result::Result<T, String>;
fn valid(id: &str) -> bool {
    id.strip_prefix("sha256:")
        .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}
impl Image {
    pub fn eligible(&self) -> bool {
        valid(&self.id) && !self.used && self.references == Some(0) && self.tags.len() <= 1
    }
}
fn array(v: &Value) -> Result<&Vec<Value>> {
    v.as_array()
        .ok_or_else(|| "Неизвестный ответ Docker".to_string())
}
pub fn parse(df: &Value, containers: &Value) -> Result<Inventory> {
    let mut ids = std::collections::HashSet::new();
    for c in array(containers)? {
        let id = c["ImageID"]
            .as_str()
            .filter(|s| valid(s))
            .ok_or("Нет ID образа контейнера")?;
        ids.insert(id);
    }
    let mut images = vec![];
    for i in array(&df["Images"])? {
        let id = i["Id"].as_str().ok_or("Нет ID образа")?.to_owned();
        let shared = i["SharedSize"].as_u64();
        let unique = shared.and_then(|s| i["Size"].as_u64()?.checked_sub(s));
        let references = i["Containers"].as_u64();
        let used = ids.contains(id.as_str()) || references.is_some_and(|n| n > 0);
        let tags = if i["RepoTags"].is_null() {
            vec![]
        } else {
            serde_json::from_value(i["RepoTags"].clone()).map_err(|_| "Неизвестный формат тегов")?
        };
        images.push(Image {
            id,
            tags,
            used,
            shared,
            unique,
            references,
        });
    }
    let mut cache = vec![];
    if let Some(items) = df["BuildCache"].as_array() {
        for c in items {
            cache.push((
                c["ID"].as_str().unwrap_or("?").to_owned(),
                c["Size"].as_u64().unwrap_or_default(),
                c["Shared"].as_bool().unwrap_or(true),
                c["InUse"].as_bool().unwrap_or(true),
            ))
        }
    }
    Ok(Inventory {
        total: df["LayersSize"]
            .as_u64()
            .ok_or("Docker не сообщил размер слоёв")?,
        images,
        cache,
    })
}

pub const LOCAL: &str = if cfg!(windows) {
    r"\\.\pipe\docker_engine"
} else {
    "/var/run/docker.sock"
};
fn decode(data: &[u8]) -> Result<Value> {
    let split = data
        .windows(4)
        .position(|p| p == b"\r\n\r\n")
        .ok_or("Нет заголовка Docker")?;
    let header = String::from_utf8_lossy(&data[..split]).to_ascii_lowercase();
    let mut body = &data[split + 4..];
    let mut decoded = vec![];
    if header.contains("transfer-encoding: chunked") {
        loop {
            let n = body
                .windows(2)
                .position(|p| p == b"\r\n")
                .ok_or("Неполный ответ")?;
            let len = usize::from_str_radix(&String::from_utf8_lossy(&body[..n]), 16)
                .map_err(|e| e.to_string())?;
            if len == 0 {
                break;
            }
            body = &body[n + 2..];
            if len > body.len().saturating_sub(2) {
                return Err("Неполный ответ".into());
            }
            decoded.extend_from_slice(&body[..len]);
            body = &body[len + 2..];
        }
        body = &decoded;
    }
    let value: Value = serde_json::from_slice(body).map_err(|e| e.to_string())?;
    if header.split_whitespace().nth(1) != Some("200") {
        return Err(value["message"].as_str().unwrap_or("Ошибка Docker").into());
    }
    Ok(value)
}
fn request(endpoint: &str, method: &str, route: &str) -> Result<Value> {
    let err = |e: std::io::Error| {
        format!("Локальный Docker недоступен. Проверьте установку, запуск и права доступа. {e}")
    };
    #[cfg(unix)]
    let mut socket = std::os::unix::net::UnixStream::connect(endpoint).map_err(err)?;
    #[cfg(unix)]
    socket
        .set_read_timeout(Some(std::time::Duration::from_secs(30)))
        .map_err(err)?;
    #[cfg(windows)]
    let mut socket = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(endpoint)
        .map_err(err)?;
    write!(socket,"{method} /v1.47/{route} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nContent-Length: 0\r\n\r\n").map_err(err)?;
    let mut data = vec![];
    socket
        .take(64 * 1024 * 1024)
        .read_to_end(&mut data)
        .map_err(err)?;
    decode(&data)
}
fn inventory(endpoint: &str) -> Result<Inventory> {
    let df = request(endpoint, "GET", "system/df")?;
    let containers = request(endpoint, "GET", "containers/json?all=1")?;
    parse(&df, &containers)
}
pub fn local() -> Result<Inventory> {
    inventory(LOCAL)
}

pub fn remove(
    confirmed: bool,
    id: &str,
    lookup: impl FnOnce(&str) -> Result<Image>,
    send: impl FnOnce(&str) -> Result<()>,
) -> Result<()> {
    if !confirmed || !valid(id) {
        return Err("Нет подтверждения или неверный ID".into());
    }
    let current = lookup(id)?;
    if current.id != id || !current.eligible() {
        return Err("Образ используется или его нельзя удалить отдельно".into());
    }
    send(id)
}
fn erase(endpoint: &str, id: &str, tags: &[String]) -> Result<()> {
    remove(
        true,
        id,
        |wanted| {
            let mut matches = inventory(endpoint)?
                .images
                .into_iter()
                .filter(|i| i.id == wanted);
            let image = matches.next().ok_or("Образ исчез")?;
            if matches.next().is_some() || image.tags != tags {
                return Err("Список тегов изменился. Обновите данные".into());
            }
            Ok(image)
        },
        |key| {
            let response = request(
                endpoint,
                "DELETE",
                &format!("images/{key}?force=false&noprune=true"),
            )?;
            if !array(&response)?
                .iter()
                .any(|e| e["Deleted"].as_str() == Some(key))
            {
                return Err("Движок не подтвердил удаление ID. Обновите данные".into());
            }
            Ok(())
        },
    )
}
pub fn delete_confirmed(id: &str, tags: &[String]) -> Result<()> {
    erase(LOCAL, id, tags)
}

#[cfg(all(test, unix))]
#[test]
#[ignore = "runs only on a temporary CI daemon"]
fn disposable_engine() {
    let socket = std::env::var("TEST_ENGINE").unwrap();
    assert!(socket.starts_with("/tmp/tmp.") && socket.ends_with("/test.sock"));
    let keep = std::env::var("KEEP_ID").unwrap();
    let target = std::env::var("REMOVE_ID").unwrap();
    let before = inventory(&socket).unwrap();
    let tags = |id: &str| {
        before
            .images
            .iter()
            .find(|i| i.id == id)
            .unwrap()
            .tags
            .clone()
    };
    assert!(before.images.iter().any(|i| i.id == keep && i.used));
    assert!(erase(&socket, &keep, &tags(&keep)).is_err());
    erase(&socket, &target, &tags(&target)).unwrap();
    let after = inventory(&socket).unwrap();
    assert!(after.images.iter().any(|i| i.id == keep));
    assert!(!after.images.iter().any(|i| i.id == target));
}
