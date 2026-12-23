use devcleaner::docker::*;
use serde_json::json;
#[test]
fn shared_layers_and_stopped_containers() {
    let id = format!("sha256:{}", "a".repeat(64));
    let id2 = format!("sha256:{}", "b".repeat(64));
    let data = json!({"LayersSize":150,"Images":[{"Id":id,"Size":100,"SharedSize":50,"Containers":0},{"Id":id2,"Size":100,"SharedSize":50,"Containers":0}],"BuildCache":[{"ID":"cache","Size":78,"Shared":true}]});
    let list = parse(&data, &json!([{"ImageID":id,"State":"exited"}])).unwrap();
    assert_eq!(list.total, 150);
    assert_eq!(list.images[0].unique, Some(50));
    assert!(!list.images[0].eligible());
    assert!(list.images[1].eligible());
    assert_eq!(list.cache.len(), 1);
    assert!(parse(&data, &json!([{}])).is_err());
}
#[test]
fn cancellation_does_not_contact_engine() {
    let r = remove(
        false,
        "bad",
        |_| panic!("cancelled"),
        |_| panic!("cancelled"),
    );
    assert!(r.is_err());
}
