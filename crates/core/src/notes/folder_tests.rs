use std::fs;

use tempfile::TempDir;

use super::*;
use crate::platform::Platform;

struct Desk {
    dir: TempDir,
    svc: Arc<CoreService>,
    folder: NoteFolder,
}

fn erase(path: &Path) -> io::Result<()> {
    fs::remove_file(path)
}

impl Desk {
    async fn new() -> Self {
        let desk = Self::unset().await;
        desk.folder.choose(Some(&desk.root())).await.unwrap();
        desk
    }

    async fn unset() -> Self {
        let (plat, ..) = Platform::fake_windows();
        let svc = Arc::new(CoreService::open_in_memory("Laptop", Arc::new(plat)).await.unwrap());
        let folder = NoteFolder::at_once(svc.clone(), erase);
        Self { dir: tempfile::tempdir().unwrap(), svc, folder }
    }

    fn root(&self) -> String {
        self.dir.path().to_str().unwrap().to_string()
    }

    async fn sync(&self) -> FolderStatus {
        self.folder.run(true).await.unwrap();
        self.folder.run(true).await.unwrap();
        self.folder.status().await.unwrap()
    }

    fn put(&self, name: &str, text: &str) {
        let path = self.dir.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn text(&self, name: &str) -> String {
        fs::read_to_string(self.dir.path().join(name)).unwrap()
    }

    fn files(&self) -> Vec<String> {
        list(self.dir.path()).unwrap().into_keys().collect()
    }

    async fn notes(&self) -> Vec<(String, String)> {
        let mut all = Vec::new();
        for item in self.svc.note_list().await.unwrap() {
            let note = self.svc.note_get(&item.id).await.unwrap();
            all.push((note.title, note.body));
        }
        all.sort();
        all
    }

    async fn only(&self) -> Note {
        let all = self.svc.note_list().await.unwrap();
        assert_eq!(all.len(), 1);
        self.svc.note_get(&all[0].id).await.unwrap()
    }
}

fn pair(title: &str, body: &str) -> (String, String) {
    (title.to_string(), body.to_string())
}

fn png(side: u32, noisy: bool) -> Vec<u8> {
    let mut n = 7u32;
    let picture = image::RgbImage::from_fn(side, side, |_, _| {
        n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        image::Rgb(if noisy { [(n >> 8) as u8, (n >> 16) as u8, (n >> 24) as u8] } else { [9, 9, 9] })
    });
    let mut out = io::Cursor::new(Vec::new());
    picture.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

#[tokio::test]
async fn edits_travel_both_ways() {
    let desk = Desk::new().await;
    let note = desk.svc.note_create("Đi chợ", "- [ ] sữa").await.unwrap();
    desk.sync().await;
    assert_eq!(desk.text("Đi chợ.md"), "- [ ] sữa");

    desk.svc.note_save(&note.id, "Đi chợ", "- [x] sữa", &note.version).await.unwrap();
    desk.sync().await;
    assert_eq!(desk.text("Đi chợ.md"), "- [x] sữa");

    desk.put("Đi chợ.md", "- [x] sữa\r\n- [ ] trứng");
    desk.sync().await;
    assert_eq!(desk.only().await.body, "- [x] sữa\n- [ ] trứng");
    assert_eq!(desk.text("Đi chợ.md"), "- [x] sữa\r\n- [ ] trứng");
}

#[tokio::test]
async fn a_colour_leaves_the_file_and_the_text_alone() {
    let desk = Desk::new().await;
    let note = desk.svc.note_create("Đi chợ", "sữa").await.unwrap();
    desk.sync().await;
    let written = || fs::metadata(desk.dir.path().join("Đi chợ.md")).unwrap().modified().unwrap();
    let before = written();
    desk.svc.note_set_color(&note.id, Some("pink")).await.unwrap();
    desk.sync().await;
    assert_eq!((desk.files(), desk.text("Đi chợ.md").as_str(), written()), (vec!["Đi chợ.md".to_string()], "sữa", before));

    desk.put("Đi chợ.md", "sữa, trứng");
    desk.sync().await;
    let now = desk.only().await;
    assert_eq!((now.body.as_str(), now.color.as_deref()), ("sữa, trứng", Some("pink")));
}

#[tokio::test]
async fn a_new_name_travels_both_ways() {
    let desk = Desk::new().await;
    let note = desk.svc.note_create("Một", "a").await.unwrap();
    desk.sync().await;
    desk.svc.note_save(&note.id, "Hai: ba", "a", &note.version).await.unwrap();
    desk.sync().await;
    assert_eq!(desk.files(), ["Hai- ba.md"]);
    assert_eq!(desk.only().await.title, "Hai: ba");

    fs::rename(desk.dir.path().join("Hai- ba.md"), desk.dir.path().join("Bốn.md")).unwrap();
    desk.sync().await;
    assert_eq!(desk.only().await.title, "Bốn");
    assert_eq!(desk.only().await.id, note.id);

    fs::rename(desk.dir.path().join("Bốn.md"), desk.dir.path().join("BỐN.md")).unwrap();
    let status = desk.sync().await;
    assert_eq!((desk.only().await.title.as_str(), status.missing.len()), ("BỐN", 0));
}

#[tokio::test]
async fn both_sides_edited_keeps_both_texts() {
    let desk = Desk::new().await;
    let note = desk.svc.note_create("Kế hoạch", "gốc").await.unwrap();
    desk.sync().await;
    desk.svc.note_save(&note.id, "Kế hoạch", "sửa trong app", &note.version).await.unwrap();
    desk.put("Kế hoạch.md", "sửa trong Obsidian");
    desk.sync().await;
    assert_eq!(desk.notes().await, [pair("Kế hoạch", "sửa trong Obsidian"), pair("Kế hoạch (bản khác)", "sửa trong app")]);
    assert_eq!(desk.text("Kế hoạch.md"), "sửa trong Obsidian");
    assert_eq!(desk.text("Kế hoạch (bản khác).md"), "sửa trong app");
}

#[tokio::test]
async fn a_new_name_in_the_app_and_new_text_outside_make_one_note() {
    let desk = Desk::new().await;
    let note = desk.svc.note_create("Cũ", "a").await.unwrap();
    desk.sync().await;
    desk.svc.note_save(&note.id, "Mới", "a", &note.version).await.unwrap();
    desk.put("Cũ.md", "a b");
    desk.sync().await;
    assert_eq!(desk.notes().await, [pair("Mới", "a b")]);
    assert_eq!(desk.files(), ["Mới.md"]);
}

#[tokio::test]
async fn a_file_gone_outside_asks_before_the_note_goes() {
    let desk = Desk::new().await;
    let note = desk.svc.note_create("Quý", "đừng mất").await.unwrap();
    desk.sync().await;
    let file = desk.dir.path().join("Quý.md");

    fs::remove_file(&file).unwrap();
    let status = desk.sync().await;
    assert_eq!(status.missing, [MissingFile { id: note.id.clone(), title: "Quý".into() }]);
    assert_eq!(desk.only().await.body, "đừng mất");
    assert!(!file.exists());

    let status = desk.folder.settle_missing(&[note.id.clone()], false).await.unwrap();
    assert_eq!((status.missing.len(), desk.text("Quý.md").as_str()), (0, "đừng mất"));

    desk.folder.settle_missing(&[note.id.clone()], true).await.unwrap();
    assert_eq!(desk.notes().await.len(), 1);

    fs::remove_file(&file).unwrap();
    desk.sync().await;
    let status = desk.folder.settle_missing(&[note.id], true).await.unwrap();
    assert_eq!((status.missing.len(), desk.notes().await.len(), file.exists()), (0, 0, false));
}

#[tokio::test]
async fn an_unreachable_folder_touches_nothing() {
    let desk = Desk::new().await;
    desk.svc.note_create("A", "a").await.unwrap();
    desk.sync().await;
    let away = desk.dir.path().with_extension("away");
    fs::rename(desk.dir.path(), &away).unwrap();
    let status = desk.sync().await;
    assert_eq!((status.problem, status.missing.len()), (Some(FolderProblem::Unavailable), 0));
    fs::rename(&away, desk.dir.path()).unwrap();
    let status = desk.sync().await;
    assert_eq!((status.problem, status.missing.len()), (None, 0));
    assert_eq!(desk.notes().await, [pair("A", "a")]);
}

#[tokio::test]
async fn a_deleted_note_takes_its_file_unless_that_was_edited() {
    let desk = Desk::new().await;
    let gone = desk.svc.note_create("Bỏ", "a").await.unwrap();
    let edited = desk.svc.note_create("Giữ", "b").await.unwrap();
    desk.sync().await;
    desk.svc.note_delete(&gone.id).await.unwrap();
    desk.svc.note_delete(&edited.id).await.unwrap();
    desk.put("Giữ.md", "b thêm");
    desk.sync().await;
    assert_eq!(desk.files(), ["Giữ.md"]);
    assert_eq!(desk.notes().await, [pair("Giữ", "b thêm")]);
}

#[tokio::test]
async fn files_already_there_join_and_the_same_note_is_not_doubled() {
    let desk = Desk::unset().await;
    desk.svc.note_create("Chung", "như nhau").await.unwrap();
    desk.svc.note_create("Khác", "trong app").await.unwrap();
    desk.put("Chung.md", "như nhau");
    desk.put("Khác.md", "trong thư mục");
    desk.put("Riêng.md", "\u{feff}mới");
    desk.put("ghi.txt", "không phải");
    assert_eq!(desk.folder.count(&desk.root()).await.unwrap(), 3);
    desk.folder.choose(Some(&desk.root())).await.unwrap();
    desk.sync().await;
    let all = [pair("Chung", "như nhau"), pair("Khác", "trong app"), pair("Khác", "trong thư mục"), pair("Riêng", "mới")];
    assert_eq!(desk.notes().await, all);
    assert_eq!(desk.files(), ["Chung.md", "Khác (2).md", "Khác.md", "Riêng.md"]);

    desk.folder.choose(None).await.unwrap();
    desk.folder.choose(Some(&desk.root())).await.unwrap();
    desk.sync().await;
    assert_eq!((desk.notes().await.len(), desk.files().len()), (4, 4));
}

#[tokio::test]
async fn an_unreadable_file_is_named_and_left_alone() {
    let desk = Desk::new().await;
    let note = desk.svc.note_create("A", "a").await.unwrap();
    desk.sync().await;
    fs::write(desk.dir.path().join("A.md"), [0xff, 0xfe, 0x00]).unwrap();
    desk.svc.note_save(&note.id, "A", "a2", &note.version).await.unwrap();
    let status = desk.sync().await;
    assert_eq!(status.skipped, ["A.md"]);
    assert_eq!(fs::read(desk.dir.path().join("A.md")).unwrap(), [0xff, 0xfe, 0x00]);
}

#[tokio::test]
async fn pictures_travel_both_ways() {
    let desk = Desk::new().await;
    let data = BASE64_STANDARD.encode(png(8, false));
    let name = desk.svc.note_image_add(&data).await.unwrap();
    desk.svc.note_create("Từ app", &format!("![]({IMAGES}/{name})")).await.unwrap();
    desk.sync().await;
    assert_eq!(fs::read(desk.dir.path().join(IMAGES).join(&name)).unwrap(), png(8, false));

    fs::write(desk.dir.path().join("Pasted image 1.png"), png(9, false)).unwrap();
    fs::write(desk.dir.path().join("to.png"), png(1200, true)).unwrap();
    let source = "![[Pasted image 1.png]] ![](to.png) ![](../x.png) ![[không có.png]]";
    desk.put("Từ Obsidian.md", source);
    desk.sync().await;
    let (_, body) = desk.notes().await.into_iter().find(|(t, _)| t == "Từ Obsidian").unwrap();
    let ids: Vec<&str> = images::used_in(&body).into_iter().collect();
    assert_eq!(ids.len(), 2);
    assert!(body.ends_with("![](../x.png) ![[không có.png]]"));
    for id in ids {
        assert!(desk.svc.note_image_file(id).await.unwrap().bytes.len() <= 2 * 1024 * 1024);
    }
    assert_eq!(desk.text("Từ Obsidian.md"), source);
}

#[tokio::test]
async fn nothing_is_written_when_nothing_changed() {
    let desk = Desk::new().await;
    desk.svc.note_create("A", "a").await.unwrap();
    desk.put("B.md", "b");
    desk.sync().await;
    let (before, versions) = (list(desk.dir.path()).unwrap(), desk.svc.note_list().await.unwrap());
    desk.sync().await;
    assert_eq!(list(desk.dir.path()).unwrap(), before);
    assert_eq!(desk.svc.note_list().await.unwrap(), versions);
}
