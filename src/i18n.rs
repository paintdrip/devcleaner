// Localized UI strings. Rust format literals stay compile-time checked;
// language choice is isolated per UI thread.
use std::cell::Cell;
thread_local! { static ENGLISH: Cell<bool> = const { Cell::new(false) }; }
pub fn english() -> bool {
    ENGLISH.get()
}
pub fn set_english(value: bool) {
    ENGLISH.set(value);
}
pub fn tr(text: &str) -> &str {
    if !english() {
        return text;
    }
    match text {
        "Демо: проверка и очистка недоступны" => "Demo: verification and cleanup are unavailable",
        "Docker не сообщил размер слоёв" => "Docker did not report layer sizes",
        "pyvenv.cfg и активация. Возможны локальные пакеты. Нужны зависимости и интернет" => "pyvenv.cfg and activation detected. Local packages may exist. Dependencies and internet may be needed.",
        "{days}+ дн." => "{days}+ days",
        "{name}  /  {} папок" => "{name}  /  {} folders",
        "{n} дн. назад" => "{n} days ago",
        "{}    слои образов" => "{}    image layers",
        "{} риск" => "{} risk",
        "Без тега" => "Untagged",
        "В корзине" => "In trash",
        "В корзине: {count}   •   Ошибок: {}   {}" => "In trash: {count}   •   Errors: {}   {}",
        "В корзину  •  {} папок  /  {}" => "Move to trash  •  {} folders  /  {}",
        "В корзину: {}" => "Moved to trash: {}",
        "Возраст папок" => "Folder age",
        "Все" => "All",
        "Все подходящие папки на всех страницах" => "All eligible folders across all pages",
        "Вся система" => "Whole system",
        "Вчера" => "Yesterday",
        "Выбрано папок: {}" => "Folders selected: {}",
        "Выбрано: {selected}" => "Selected: {selected}",
        "Выбрано: {selected}/{count}" => "Selected: {selected}/{count}",
        "Выбрать всё" => "Select all",
        "Выбрать папки и сохранить" => "Choose and save folders",
        "Выбрать папку" => "Choose folder",
        "Выбрать рекомендованное на всех страницах" => "Select recommended on all pages",
        "Высокий" => "High",
        "Выход сборки рядом с манифестом. Возможны ручные правки. Восстановление не гарантировано" => "Build output next to a manifest. Manual edits may exist. Recovery is not guaranteed.",
        "Где хранятся ваши проекты?" => "Where are your projects stored?",
        "Далее" => "Next",
        "Движок не подтвердил удаление ID. Обновите данные" => "Engine did not confirm removal of this ID. Refresh data",
        "Добавить папку" => "Add folder",
        "Журнал недоступен: {e}" => "History unavailable: {e}",
        "Зависимости" => "Dependencies",
        "Защищённая папка" => "Protected folder",
        "Исключения" => "Exclusions",
        "Исключить" => "Exclude",
        "Исключить проект" => "Exclude project",
        "Исключить эту папку" => "Exclude this folder",
        "Использование окружений в других процессах не проверяется. Место освободится после опустошения корзины." => "Other processes may use these environments. Space is reclaimed after the trash is emptied.",
        "Используется контейнером" => "Used by a container",
        "История" => "History",
        "История очисток" => "Cleanup history",
        "Ищем проекты" => "Scanning projects",
        "Каталог зависимостей или сборки рядом с манифестом. Для пересборки может понадобиться интернет. Правки могут потеряться" => "Dependencies or build directory next to a manifest. Rebuilding may need internet. Local edits may be lost.",
        "Корзина" => "Trash",
        "Корзина, файлы и исключения останутся без изменений." => "Trash, files and exclusions remain unchanged.",
        "Кэш" => "Cache",
        "Кэш менеджера пакетов. Повторное скачивание требует сети, возможны локальные изменения" => "Package manager cache. Redownloading requires internet; local changes may exist.",
        "Кэш сборки · {} · только просмотр" => "Build cache · {} · read only",
        "Кэши" => "Caches",
        "Кэши пакетов" => "Package caches",
        "Кэши пакетов текущего пользователя" => "Current user's package caches",
        "Логический размер. Жёсткие ссылки, сжатие и разреженные файлы влияют на занятое место." => "Logical size. Hard links, compression and sparse files affect physical usage.",
        "Локальные диски без служебных каталогов" => "Local disks excluding system directories",
        "Любой риск" => "Any risk",
        "Наборы папок" => "Workspaces",
        "Назад" => "Back",
        "Найти проект по пути" => "Find project by path",
        "Настройки" => "Settings",
        "Не используется · Проверить удаление" => "Unused · Review removal",
        "Незавершённый отчёт. Очистка отключена" => "Incomplete report. Cleanup disabled.",
        "Неизвестный ответ Docker" => "Unknown Docker response",
        "Неизвестный формат тегов" => "Unknown tag format",
        "Необратимо удалить один образ?" => "Permanently remove one image?",
        "Неполный ответ" => "Incomplete response",
        "Нет ID образа" => "Missing image ID",
        "Нет ID образа контейнера" => "Missing container image ID",
        "Нет данных для сравнения" => "No comparison data",
        "Нет даты" => "Unknown date",
        "Нет доступных дисков" => "No available disks",
        "Нет заголовка Docker" => "Missing Docker header",
        "Нет папки данных" => "Data directory unavailable",
        "Нет папок с низким риском. Проверьте содержимое вручную." => "No low-risk folders. Check contents manually.",
        "Нет подтверждения или неверный ID" => "Confirmation missing or invalid ID",
        "Нет подтверждения состава кэша. Восстановление не гарантировано" => "Cache contents not verified. Recovery is not guaranteed.",
        "Нет подходящих папок. Проверьте фильтры и исключения." => "No matching folders. Check filters and exclusions.",
        "Низкий" => "Low",
        "Обзор" => "Overview",
        "Обновить" => "Refresh",
        "Образ используется или его нельзя удалить отдельно" => "Image is in use or cannot be removed individually",
        "Образ исчез" => "Image no longer exists",
        "Образ не привязан к контейнерам, включая остановленные. Будет повторная проверка. Корзины нет. Для восстановления нужен реестр или исходники." => "No containers, including stopped ones, reference this image. It will be checked again. No trash recovery. A registry or sources are required to restore it.",
        "Образы · {}" => "Images · {}",
        "Общие {}    Уникальные {}" => "Shared {}    Unique {}",
        "Общие слои учтены один раз. Объём кэша отдельно. Отсутствие тега не означает, что образ не нужен." => "Shared layers are counted once. Cache is separate. An untagged image may still be needed.",
        "Окружения Python" => "Python environments",
        "Остановить" => "Stop",
        "От" => "From",
        "Открыть папку" => "Open folder",
        "Отмена" => "Cancel",
        "Очистить историю" => "Clear history",
        "Очистить только журнал?" => "Clear the history only?",
        "Очистка прервана. Повторите сканирование." => "Cleanup interrupted. Scan again.",
        "Ошибка Docker" => "Docker error",
        "Ошибка журнала: {e}" => "History error: {e}",
        "Ошибка сканирования" => "Scan failed",
        "Ошибка сохранения: {e}" => "Could not save: {e}",
        "Ошибка: {e}" => "Error: {e}",
        "Ошибки чтения. Снимок не сохранён" => "Read errors. Snapshot was not saved.",
        "Ошибок: {}" => "Errors: {}",
        "Папки переместятся целиком, включая локальные изменения. Проверьте dist, build и окружения Python. Закройте сборки. Зависимости может потребоваться установить заново." => "Entire folders, including local changes, will be moved. Check dist, build and Python environments. Stop builds first. Dependencies may need to be installed again.",
        "Папок: {count}" => "Folders: {count}",
        "Первый снимок для этой области" => "First snapshot for this scope",
        "Переместить в корзину" => "Move to trash",
        "Перенос в корзину" => "Moving to trash",
        "По дате" => "By date",
        "По имени" => "By name",
        "По категориям" => "By category",
        "По объёму" => "By size",
        "Повторить" => "Scan again",
        "Подробнее" => "Details",
        "Пока нет записей" => "No entries yet",
        "Последние 500 записей  •  время, результат, размер и путь" => "Last 500 entries  •  time, status, size and path",
        "Предварительно найдено: {}" => "Provisional results: {}",
        "Проверено объектов: {}" => "Items checked: {}",
        "Проверено: {}   Ссылок: {}   Исключено: {}" => "Checked: {}   Links: {}   Excluded: {}",
        "Проверить все диски" => "Scan all disks",
        "Проверить и очистить" => "Review and clean",
        "Проверка не завершена. Очистка заблокирована" => "Verification incomplete. Cleanup blocked.",
        "Проверьте размер зависимостей, сборок и кэшей." => "Check the size of dependencies, builds and caches.",
        "Проекты" => "Projects",
        "Путь изменился или каталог не подходит для очистки" => "Path changed or folder is not eligible for cleanup",
        "Рабочие папки" => "Workspaces",
        "Раздел первого результата сканирования" => "Volume of the first scan result",
        "Результаты" => "Results",
        "Рекомендованные" => "Recommended",
        "Рост не обнаружен" => "No growth detected",
        "Самые объёмные" => "Largest projects",
        "Сбой обращения к Docker" => "Docker request failed",
        "Сборки" => "Builds",
        "Сброс фильтров" => "Reset filters",
        "Свободно на разделе" => "Free on volume",
        "Сегодня" => "Today",
        "Сканирование не меняет файлы" => "Scanning does not modify files",
        "Снять" => "Remove",
        "Снять выбор" => "Clear selection",
        "Содержимое изменилось после сканирования. Повторите поиск" => "Contents changed since the scan. Scan again.",
        "Список тегов изменился. Обновите данные" => "Tag list changed. Refresh data",
        "Средний" => "Medium",
        "Ссылка, репозиторий или специальный файл" => "Link, repository or special file",
        "Только байткод Python. При наличии исходников создаётся повторно без интернета" => "Python bytecode only. Regenerated without internet when sources are available.",
        "Только просмотр • несколько тегов или неполные данные" => "View only • multiple tags or incomplete data",
        "Убрать" => "Remove",
        "Удалить безвозвратно" => "Remove permanently",
        "Удалён {id}" => "Removed {id}",
        "Что выросло с прошлого раза?" => "What grew since the last scan?",
        "Шрифт Manrope и лицензия" => "Manrope font and license",
        "Эти папки, их содержимое и содержащие их каталоги защищены от очистки." => "These folders, their contents and containing directories are protected from cleanup.",
        "используется" => "in use",
        "нет данных" => "No data",
        "общий" => "shared",
        "отдельный" => "unique",
        "свободен" => "unused",
        "Ошибка чтения" => "Read error",
        "Пользовательское исключение" => "User exclusion",
        "Символическая ссылка или reparse point" => "Symbolic link or reparse point",
        "Точка монтирования" => "Mount point",
        "Вложенный репозиторий" => "Nested repository",
        "Каталог изменился при сканировании" => "Folder changed during the scan",
        "В каталоге есть отслеживаемые Git файлы" => "Folder contains Git-tracked files",
        "Не удалось проверить индекс Git" => "Could not verify the Git index",
        "Состав байткода будет проверен перед подтверждением" => "Bytecode contents will be checked before confirmation",
        "Выйти из демо" => "Exit demo",
        "Выросло" => "Grew",
        "Демо · вымышленные данные · только просмотр" => "Demo · synthetic data · read only",
        "До снимка" => "To snapshot",
        "Изменения не обнаружены" => "No changes detected",
        "Измеренный логический размер, не объём освобождения" => "Measured logical size, not reclaimable space",
        "История снимков" => "Snapshot history",
        "Исчезло из скана" => "Missing from scan",
        "Каталог изменился после сканирования. Повторите поиск" => "Folder changed since the scan. Scan again.",
        "Не найден проверенный байткод." => "No verified bytecode found.",
        "Не равно освобождённому месту" => "Not the amount of space reclaimed",
        "Неизвестно" => "Unknown",
        "Неизвестный индекс Git" => "Unknown Git index",
        "Нужны два снимка одной области. Повторите сканирование." => "Two snapshots of the same scope are required. Scan again.",
        "От снимка" => "From snapshot",
        "Откройте историю снимков для сравнения." => "Open snapshot history to compare.",
        "Попробовать демо" => "Try demo",
        "Появилось" => "Added",
        "Проверить рекомендуемый байткод" => "Review recommended bytecode",
        "Проверка прервана. Ничего не перемещено." => "Verification interrupted. Nothing was moved.",
        "Проверяем выбранные папки" => "Verifying selected folders",
        "Размер переполнен" => "Size overflow",
        "Сведения о разделах не означают, что найденные файлы можно освободить." => "Volume information does not mean the detected files can be reclaimed.",
        "Свободное место по разделам" => "Free space by volume",
        "Сравнение логического размера. Не доказывает причину роста или освобождённый объём." => "Comparison of logical sizes. Does not establish why a folder grew or how much space was reclaimed.",
        "Ссылка в родительском пути" => "Link in parent path",
        "Только просмотр · размер может быть неполным" => "View only · size may be incomplete",
        "Уменьшилось" => "Shrank",
        "Часть данных недоступна; отсутствие записи не означает удаление." => "Some data is unavailable; a missing entry does not imply deletion.",
        other => other,
    }
}
macro_rules! trf {
    ($ru:literal, $en:literal $(, $($arg:tt)*)?) => {
        if $crate::i18n::english() { format!($en $(, $($arg)*)?) } else { format!($ru $(, $($arg)*)?) }
    };
}
#[cfg(test)]
mod tests {
    #[test]
    fn new_safety_and_growth_labels_are_localized() {
        super::set_english(true);
        assert_eq!(
            super::tr("В каталоге есть отслеживаемые Git файлы"),
            "Folder contains Git-tracked files"
        );
        assert_eq!(
            super::tr("Каталог изменился после сканирования. Повторите поиск"),
            "Folder changed since the scan. Scan again."
        );
        assert_eq!(
            super::tr("Проверка прервана. Ничего не перемещено."),
            "Verification interrupted. Nothing was moved."
        );
        assert_eq!(
            super::tr("Демо · вымышленные данные · только просмотр"),
            "Demo · synthetic data · read only"
        );
        assert_eq!(super::tr("Исчезло из скана"), "Missing from scan");
        assert_eq!(super::tr("Неизвестно"), "Unknown");
        assert_eq!(
            super::tr("Свободное место по разделам"),
            "Free space by volume"
        );
        super::set_english(false);
        assert_eq!(super::tr("Неизвестно"), "Неизвестно");
    }

    #[test]
    fn switch_languages_and_preserve_unknown_text() {
        super::set_english(false);
        assert_eq!(super::tr("Проекты"), "Проекты");
        super::set_english(true);
        assert_eq!(super::tr("Проекты"), "Projects");
        assert_eq!(super::tr("my/custom/path"), "my/custom/path");
        let count = 3;
        assert_eq!(trf!("Папок: {count}", "Folders: {count}"), "Folders: 3");
        assert_eq!(trf!("Ошибок: {}", "Errors: {}", count), "Errors: 3");
        assert_eq!(std::thread::spawn(super::english).join().unwrap(), false);
        super::set_english(false);
        assert_eq!(trf!("Папок: {count}", "Folders: {count}"), "Папок: 3");
    }
}
