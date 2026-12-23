use std::sync::Arc;

use self_manager_core::platform::{FakeAgents, FakeWeb, Platform};
use self_manager_core::service::CoreService;
use self_manager_core::sync::merge;
use self_manager_core::theme::color::{Color, AA, BLACK, WHITE};
use self_manager_core::theme::schema::choices;
use self_manager_core::theme::{pictures, Device, Theme};
use serde_json::{json, Value};

struct World {
    svc: CoreService,
    web: Arc<FakeWeb>,
    agents: Arc<FakeAgents>,
}

async fn world() -> World {
    let (mut plat, ..) = Platform::fake_windows();
    let web = Arc::new(FakeWeb::default());
    let agents = Arc::new(FakeAgents::default());
    plat.web = web.clone();
    plat.agents = agents.clone();
    World { svc: CoreService::open_in_memory("Test", Arc::new(plat)).await.unwrap(), web, agents }
}

fn valid() -> Value {
    json!({
        "meta": { "name": "Biển" },
        "colors": {
            "background": "#EAF6FF", "surface": "#FFFFFF", "primary": "#0B6FB8", "accent": "#BDE6FF",
            "text": "#0F2A3D", "text_muted": "#4C6779", "danger": "#C0392B", "success": "#2E8B57"
        }
    })
}

fn photo(rgb: [u8; 3]) -> String {
    let mut out = Vec::new();
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(60, 40, image::Rgb(rgb)))
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    pictures::encode(&out)
}

fn c(hex: &str) -> Color {
    Color::parse(hex).unwrap()
}

fn assert_readable(theme: &Theme) {
    let k = &theme.colors;
    let backs = [c(&k.background), c(&k.surface), c(&theme.background.gradient_to)];
    if theme.background.kind == "image" {
        let over = |p: Color| p.mix(c(&k.background), theme.background.overlay);
        assert!(c(&k.text).contrast(over(BLACK)) >= AA && c(&k.text).contrast(over(WHITE)) >= AA);
    }
    let t = theme.tokens();
    for ink in ["--chu", "--chu-phu"] {
        for back in ["--nen", "--be-mat", "--be-mat-2", "--chinh-nhat", "--nhan-nhat", "--vang-nhat", "--o-deadline-nhat",
            "--o-quan-trong-nhat", "--o-khong-qt-nhat", "--o-nho-nhat", "--buoi-sang", "--buoi-chieu", "--buoi-toi", "--buoi-khuya"] {
            assert!(c(&t[ink]).contrast(c(&t[back])) >= AA, "{ink} on {back}: {} on {}", t[ink], t[back]);
        }
        backs.iter().for_each(|b| assert!(c(&t[ink]).contrast(*b) >= AA));
    }
    for (ink, back) in [("--tren-chinh", "--chinh"), ("--tren-nhan", "--nhan"), ("--tren-chu", "--chu"), ("--tren-nguy", "--nguy-hiem"),
        ("--nguy-hiem", "--be-mat"), ("--chinh-dam", "--be-mat"), ("--chinh-dam", "--chinh-nhat"), ("--nhan-tren-chu", "--chu")] {
        assert!(c(&t[ink]).contrast(c(&t[back])) >= AA, "{ink} on {back}");
    }
}

#[test]
fn unknown_fields_are_dropped_and_numbers_pulled_into_range() {
    let mut v = valid();
    v["css"] = json!("body{display:none}");
    v["colors"]["evil"] = json!("url(https://x)");
    v["shape"] = json!({ "radius": 900, "border_width": -4, "shadow": "glow", "onclick": "x" });
    v["typography"] = json!({ "base_size": 90, "heading_weight": 640 });
    v["background"] = json!({ "kind": "image", "image": "https://evil.example/a.png", "overlay": 7 });
    v["decorations"] = json!([
        { "slot": "header", "sticker": "crown", "size": 5000, "opacity": 0 },
        { "slot": "header", "sticker": "star" },
        { "slot": "top_left", "image": "../../secret.png" },
        { "slot": "top_right", "sticker": "<script>" }
    ]);
    v["icons"] = json!({ "set": "lucide", "areas": { "goals": "crown", "diary": "no-such-icon", "hack": "star" } });
    let t = Theme::read(&v, Device::Phone, &[]).unwrap();
    assert_eq!((t.shape.radius, t.shape.border_width), (24.0, 0.0));
    assert_eq!((t.typography.base_size, t.typography.heading_weight), (17.0, 600.0));
    assert_eq!((t.background.kind.as_str(), &t.background.image), ("color", &None));
    assert_eq!(t.decorations.len(), 1);
    assert_eq!((t.decorations[0].size, t.decorations[0].opacity), (160.0, 0.1));
    assert_eq!(t.icons.areas.len(), 1);
    let out = serde_json::to_string(&t).unwrap();
    for bad in ["evil", "css", "script", "secret", "onclick", "hack"] {
        assert!(!out.contains(bad), "{bad}");
    }
    // Reading what was written changes nothing more.
    assert_eq!(Theme::read(&serde_json::from_str(&out).unwrap(), Device::Phone, &[]).unwrap(), t);
}

#[test]
fn wrong_types_and_names_are_refused_with_a_reason() {
    let refused = |path: &str, bad: Value| {
        let mut v = valid();
        v["typography"] = json!({});
        v["background"] = json!({});
        v["effects"] = json!({});
        *v.pointer_mut(path.rsplit_once('/').unwrap().0).unwrap().as_object_mut().unwrap()
            .entry(path.rsplit_once('/').unwrap().1).or_insert(Value::Null) = bad;
        let problems = Theme::read(&v, Device::Laptop, &[]).unwrap_err();
        assert!(problems[0].contains(path.rsplit_once('/').unwrap().1), "{problems:?}");
    };
    refused("/colors/text", json!("red"));
    refused("/colors/text", json!("#000; background: url(x)"));
    refused("/colors/primary", Value::Null);
    refused("/typography/font", json!("Comic Sans"));
    refused("/typography/base_size", json!("15px"));
    refused("/background/kind", json!("video"));
    refused("/effects/sparkle", json!("yes"));
    refused("/decorations", json!("many"));
    assert!(Theme::read(&json!([]), Device::Laptop, &[]).is_err());
}

#[test]
fn every_theme_ends_up_readable() {
    for look in [Device::Laptop, Device::Phone].iter().flat_map(|d| {
        self_manager_core::theme::presets::all().into_iter().map(|p| Theme::read(&p, *d, &[]).unwrap())
    }) {
        assert_readable(&look);
    }
    // A grid of clashing colours, with and without a gradient or a picture behind the text.
    let shades = ["#000000", "#FFFFFF", "#808080", "#FF0000", "#00FF00", "#1A2B7C", "#FFD1E8"];
    let ids = vec!["a".to_string()];
    for bg in shades {
        for surface in shades {
            for ink in shades {
                for kind in ["color", "gradient", "image"] {
                    let v = json!({
                        "colors": { "background": bg, "surface": surface, "primary": ink, "accent": surface,
                            "text": ink, "text_muted": bg, "danger": surface, "success": ink },
                        "background": { "kind": kind, "gradient_to": ink, "image": "a", "overlay": 0 }
                    });
                    assert_readable(&Theme::read(&v, Device::Laptop, &ids).unwrap());
                }
            }
        }
    }
}

#[test]
fn presets_keep_every_name_they_use() {
    let ch = choices();
    for p in self_manager_core::theme::presets::all() {
        let t = Theme::read(&p, Device::Laptop, &[]).unwrap();
        assert_eq!(t.decorations.len(), p["decorations"].as_array().unwrap().len());
        assert_eq!(t.icons.areas.len(), p["icons"]["areas"].as_object().unwrap().len());
        assert!(ch.fonts.contains_key(&t.typography.font));
    }
}

#[tokio::test]
async fn apply_go_back_and_reset() {
    let w = world().await;
    let s = &w.svc;
    assert!(s.theme_get(Device::Laptop).await.unwrap().look.is_none());

    for n in 0..12 {
        let mut v = valid();
        v["meta"]["name"] = json!(format!("Bản {n}"));
        s.theme_apply(&[Device::Laptop], &v).await.unwrap();
    }
    let st = s.theme_get(Device::Laptop).await.unwrap();
    assert_eq!(st.look.unwrap().theme.meta.name, "Bản 11");
    let names: Vec<_> = st.versions.iter().map(|v| v.name.as_str()).collect();
    assert_eq!(names.len(), 10);
    assert_eq!((names[0], names[9]), ("Bản 11", "Bản 2"));
    assert!(s.theme_get(Device::Phone).await.unwrap().look.is_none());

    // A bad theme changes nothing.
    let err = s.theme_apply(&[Device::Laptop, Device::Phone], &json!({ "colors": {} })).await.unwrap_err();
    assert_eq!(err.details.reason, "invalid_theme");
    assert_eq!(s.theme_get(Device::Laptop).await.unwrap().look.unwrap().theme.meta.name, "Bản 11");

    s.theme_restore(&st.versions[4].id).await.unwrap();
    let st = s.theme_get(Device::Laptop).await.unwrap();
    assert_eq!(st.look.unwrap().theme.meta.name, "Bản 7");
    assert_eq!(st.versions.len(), 10);

    let st = s.theme_reset(Device::Laptop).await.unwrap();
    assert!(st.look.is_none());
    assert_eq!(st.versions.len(), 10);

    s.theme_apply(&[Device::Laptop, Device::Phone], &valid()).await.unwrap();
    assert_eq!(s.theme_get(Device::Phone).await.unwrap().look.unwrap().theme.meta.device, Device::Phone);
    // The ordinary settings are untouched by theme rows.
    assert_eq!(s.settings_get().await.unwrap().prep_minutes, 10);
}

#[tokio::test]
async fn pictures_are_used_shared_and_forgotten() {
    let w = world().await;
    let s = &w.svc;
    let img = s.theme_image_add("bien.png", &photo([10, 120, 200])).await.unwrap();
    assert_eq!(s.theme_image_add("again.png", &photo([10, 120, 200])).await.unwrap().id, img.id);
    assert_eq!(s.theme_images().await.unwrap().len(), 1);
    assert!(s.theme_image_data(&img.id).await.unwrap().starts_with("data:image/jpeg;base64,"));

    let mut v = valid();
    v["background"] = json!({ "kind": "image", "image": img.id, "overlay": 0.7 });
    v["decorations"] = json!([{ "slot": "header", "image": img.id }]);
    s.theme_apply(&[Device::Laptop], &v).await.unwrap();
    let file = s.theme_export(Device::Laptop).await.unwrap();

    // Another person opens the file: the picture comes along, nothing is applied yet.
    let other = world().await;
    let look = other.svc.theme_import(Device::Phone, &file).await.unwrap();
    let theirs = other.svc.theme_images().await.unwrap();
    assert_eq!(theirs.len(), 1);
    assert_eq!(look.theme.background.image.as_deref(), Some(theirs[0].id.as_str()));
    assert_eq!(look.theme.decorations[0].image.as_deref(), Some(theirs[0].id.as_str()));
    assert!(other.svc.theme_get(Device::Phone).await.unwrap().look.is_none());
    for bad in ["{}", "nope", r#"{"self_manager_theme":1,"theme":{}}"#] {
        assert!(other.svc.theme_import(Device::Phone, bad).await.is_err());
    }

    s.theme_image_delete(&img.id).await.unwrap();
    let look = s.theme_get(Device::Laptop).await.unwrap().look.unwrap();
    assert_eq!((look.theme.background.kind.as_str(), look.theme.decorations.len()), ("color", 0));
    assert!(s.theme_image_data(&img.id).await.is_err());
    assert!(s.theme_image_add("x.svg", &pictures::encode(b"<svg/>")).await.is_err());

    for n in 0..12 {
        s.theme_image_add("n", &photo([n * 20, 0, 0])).await.unwrap();
    }
    assert_eq!(s.theme_image_add("n", &photo([1, 255, 1])).await.unwrap_err().details.reason, "too_many_images");
}

#[tokio::test]
async fn a_phone_look_made_on_the_laptop_reaches_the_phone() {
    let (laptop, phone) = (world().await, world().await);
    let img = laptop.svc.theme_image_add("nen", &photo([200, 100, 50])).await.unwrap();
    let mut v = valid();
    v["background"] = json!({ "kind": "image", "image": img.id });
    laptop.svc.theme_apply(&[Device::Phone], &v).await.unwrap();

    let mut tx = laptop.svc.pool.begin().await.unwrap();
    let rows = merge::export_rows(&mut tx, 0).await.unwrap();
    drop(tx);
    let mut tx = phone.svc.pool.begin().await.unwrap();
    let areas = merge::merge_rows(&mut tx, &rows, &phone.svc.plat).await.unwrap();
    tx.commit().await.unwrap();
    assert!(areas.contains("settings"));
    let look = phone.svc.theme_get(Device::Phone).await.unwrap().look.unwrap();
    assert_eq!(look.theme.background.image, Some(img.id));
}

async fn with_key(w: &World) {
    w.svc.ai_save("openai", None, None, "sk-test-12345678", "123456").await.unwrap();
}

fn openai(text: &str) -> Vec<u8> {
    json!({ "choices": [{ "message": { "content": text } }] }).to_string().into_bytes()
}

fn asked(w: &World, n: usize) -> Value {
    serde_json::from_slice(&w.web.requests.lock().unwrap()[n].2).unwrap()
}

#[tokio::test]
async fn the_ai_designs_and_corrects_itself() {
    let w = world().await;
    with_key(&w).await;
    let img = w.svc.theme_image_add("mèo", &photo([1, 2, 3])).await.unwrap();
    w.web.reply(200, openai("Sorry, no."));
    w.web.reply(200, openai(r##"{"colors":{"background":"pink"}}"##));
    w.web.reply(200, openai(&format!("Here you go:\n```json\n{}\n```\nEnjoy }}", valid())));
    let look = w.svc.theme_design(Device::Laptop, "tông biển", &[img.id.clone()], None, Some("123456")).await.unwrap();
    assert_eq!(look.theme.meta.name, "Biển");
    assert_readable(&look.theme);
    // Only a preview: nothing is in use yet.
    assert!(w.svc.theme_get(Device::Laptop).await.unwrap().look.is_none());

    let first = asked(&w, 0);
    assert!(first["messages"][0]["content"].as_str().unwrap().contains("text_muted"));
    let text = first["messages"][1]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("tông biển") && text.contains(&img.id) && text.contains("mèo"));
    assert!(first["messages"][1]["content"][1]["image_url"]["url"].as_str().unwrap().starts_with("data:image/jpeg"));
    let third = asked(&w, 2).to_string();
    assert!(third.contains("colors.background must be a hex colour"));
}

#[tokio::test]
async fn three_bad_answers_stop_and_keep_the_old_look() {
    let w = world().await;
    with_key(&w).await;
    w.svc.theme_apply(&[Device::Laptop], &valid()).await.unwrap();
    for _ in 0..4 {
        w.web.reply(200, openai("{}"));
    }
    let e = w.svc.theme_design(Device::Laptop, "x", &[], Some(&valid()), Some("123456")).await.unwrap_err();
    assert_eq!(e.details.reason, "ai_bad_theme");
    assert_eq!(w.web.requests.lock().unwrap().len(), 3);
    assert!(asked(&w, 0).to_string().contains("The theme so far"));
    assert_eq!(w.svc.theme_get(Device::Laptop).await.unwrap().look.unwrap().theme.meta.name, "Biển");
}

#[tokio::test]
async fn a_model_without_eyes_gets_the_words_only() {
    let w = world().await;
    with_key(&w).await;
    let img = w.svc.theme_image_add("mèo", &photo([1, 2, 3])).await.unwrap();
    w.web.reply(400, r#"{"error":{"message":"image input not supported"}}"#);
    w.web.reply(200, openai(&valid().to_string()));
    w.svc.theme_design(Device::Laptop, "x", &[img.id], None, Some("123456")).await.unwrap();
    assert!(!asked(&w, 1).to_string().contains("image_url"));
}

#[tokio::test]
async fn an_installed_program_designs_without_tools_or_pin() {
    let w = world().await;
    let e = w.svc.theme_design(Device::Laptop, "x", &[], None, None).await.unwrap_err();
    assert_eq!(e.details.reason, "agent_not_chosen");

    w.agents.install("claude", "C:\\claude.cmd");
    w.svc.ai_choose_agent(Some("claude")).await.unwrap();
    w.agents.script(&[
        &json!({"type": "system", "subtype": "init", "tools": [], "mcp_servers": []}).to_string(),
        &json!({"type": "result", "is_error": false, "result": valid().to_string()}).to_string(),
    ]);
    let look = w.svc.theme_design(Device::Phone, "hacker", &[], None, None).await.unwrap();
    assert_eq!(look.theme.meta.device, Device::Phone);
    let runs = w.agents.runs.lock().unwrap().clone();
    // A .cmd file takes neither line breaks nor long arguments.
    assert!(runs[0].1.iter().all(|a| !a.contains('\n') && a.len() < 500));
    let sent: Value = serde_json::from_str(&runs[0].2[0]).unwrap();
    let content = sent["message"]["content"].as_array().unwrap();
    assert_eq!(content.len(), 1);
    assert!(content[0]["text"].as_str().unwrap().contains("hacker"));
}
