//! Projects, generator, Explorer bar and export the way the frontend uses them.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use themeloom_app_lib::api::{dispatch, AppState};
use themeloom_core::pe::{ResId, ResourceSet};
use themeloom_core::{ShellStyle, UiFile};
use themeloom_project::Project;

const UI: &str = "<style resid=taskpane>\r\nelement [id=atom(sectionlist)]\r\n{\r\n\
    background: gradient(argb(0,123,162,231), argb(0,99,117,214), 1);\r\n}\r\n</style>\r\n";

fn temp(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

struct App(AppState);

impl App {
    fn new() -> App {
        App(AppState::default())
    }

    fn try_call(&self, cmd: &str, args: Value) -> Result<Value, String> {
        dispatch(&self.0, cmd, args)
    }

    #[track_caller]
    fn call(&self, cmd: &str, args: Value) -> Value {
        self.try_call(cmd, args)
            .unwrap_or_else(|e| panic!("{cmd}: {e}"))
    }

    /// A new document in the flat look.
    fn generate(&self) -> Value {
        let look = self.call("looks", Value::Null)["presets"][1]["look"].clone();
        self.call("generate", json!({ "name": "Test", "look": look }))
    }

    fn set_background(&self, value: &str) -> Value {
        let args = json!({ "scheme": "NormalColor", "size": "NormalSize", "allSizes": true,
            "section": "SysMetrics", "key": "Background", "value": value });
        self.call("set_value", args)
    }

    fn background(&self) -> String {
        let args =
            json!({ "scheme": "NormalColor", "size": "NormalSize", "section": "SysMetrics" });
        let section = self.call("section", args);
        let mut props = section["props"].as_array().unwrap().iter();
        let found = props.find(|p| p["key"] == "Background").unwrap();
        found["value"].as_str().unwrap().to_string()
    }

    fn explorer_value(&self) -> String {
        let args = json!({ "scheme": "NormalColor", "section": "taskpane.element#sectionlist" });
        let part = self.call("explorer_part", args);
        part["props"][0]["value"].as_str().unwrap().to_string()
    }
}

#[test]
fn a_changed_color_is_there_after_saving_and_opening_a_project() {
    let dir = temp("project-color").join("mine");
    let app = App::new();
    let v = app.generate();
    assert_eq!((&v["dirty"], &v["path"]), (&json!(true), &Value::Null));
    let v = app.call("save_project", json!({ "path": dir }));
    assert_eq!(
        (&v["dirty"], &v["kind"]),
        (&json!(false), &json!("project"))
    );

    let v = app.set_background("1 2 3");
    assert_eq!((&v["dirty"], &v["canUndo"]), (&json!(true), &json!(true)));
    app.call("save_project", json!({ "path": dir }));

    let app = App::new();
    // Its theme.toml stands for the folder.
    let v = app.call("open", json!({ "path": dir.join("theme.toml") }));
    assert_eq!(v["path"], json!(dir));
    assert_eq!((&v["dirty"], &v["name"]), (&json!(false), &json!("Test")));
    assert_eq!(app.background(), "1 2 3");
}

#[test]
fn no_other_folder_is_overwritten() {
    let dir = temp("project-foreign");
    fs::write(dir.join("notes.txt"), "mine").unwrap();
    let app = App::new();
    app.generate();
    let e = app.try_call("save_project", json!({ "path": dir }));
    assert!(e.unwrap_err().contains("not empty"));
    assert_eq!(app.call("summary", Value::Null)["dirty"], true);
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
}

#[test]
fn a_style_from_a_project_is_a_copy() {
    let dir = temp("style-copy");
    let app = App::new();
    app.generate();
    app.call("save_project", json!({ "path": dir.join("p") }));
    app.set_background("4 5 6");
    let file = dir.join("Copy.msstyles");
    let v = app.call("save_style", json!({ "path": file }));
    assert_eq!(v["copy"], true);
    assert_eq!(v["summary"]["kind"], "project");
    assert_eq!(
        v["summary"]["dirty"], true,
        "the project itself is not saved"
    );

    let v = app.call("open", json!({ "path": file }));
    assert_eq!((&v["kind"], &v["dirty"]), (&json!("style"), &json!(false)));
    assert_eq!(app.background(), "4 5 6");
}

#[test]
fn a_style_file_cannot_hold_a_wallpaper() {
    let dir = temp("style-wallpaper");
    let picture = dir.join("hills.bmp");
    fs::write(&picture, b"BM123").unwrap();
    let app = App::new();
    app.generate();
    let v = app.call(
        "set_desktop",
        json!({ "slot": "wallpaper", "path": picture }),
    );
    assert_eq!(v["desktop"]["wallpaper"], "hills.bmp");
    app.call(
        "set_desktop",
        json!({ "slot": "position", "value": "tile" }),
    );
    let v = app.call("save_style", json!({ "path": dir.join("A.msstyles") }));
    assert_eq!(v["withoutDesktop"], true);
    assert_eq!(v["summary"]["dirty"], true, "closing still asks");

    app.call("save_project", json!({ "path": dir.join("p") }));
    let v = app.call("open", json!({ "path": dir.join("p") }));
    assert_eq!(v["desktop"]["wallpaper"], "hills.bmp");
    assert_eq!(v["desktop"]["wallpaperPosition"], "tile");
    let v = app.call("set_desktop", json!({ "slot": "wallpaper", "path": null }));
    assert_eq!(v["desktop"]["wallpaper"], Value::Null);
    let v = app.call("undo", Value::Null);
    assert_eq!(v["desktop"]["wallpaper"], "hills.bmp");
}

#[test]
fn the_generator_replaces_the_style_and_keeps_the_rest() {
    let dir = temp("regenerate");
    fs::write(dir.join("a.cur"), [0, 0, 2, 0]).unwrap();
    let app = App::new();
    app.generate();
    app.call(
        "set_desktop",
        json!({ "slot": "cursor", "key": "Arrow", "path": dir.join("a.cur") }),
    );
    let before = app.background();
    let neon = app.call("looks", Value::Null)["presets"][2]["look"].clone();
    assert_eq!(neon["gloss"], json!(0.4), "a number people can read");
    let v = app.call("preview_generate", json!({ "look": neon }));
    assert_eq!(
        (&v["previewing"], &v["name"]),
        (&json!(true), &json!("Test"))
    );
    assert_eq!(v["desktop"]["cursors"]["Arrow"], "a.cur");
    let neon_background = app.background();
    assert_ne!(neon_background, before);
    app.call("cancel_preview", Value::Null);
    assert_eq!(app.background(), before);
    app.call("preview_generate", json!({ "look": neon }));
    app.call("commit_preview", Value::Null);
    assert_eq!(app.background(), neon_background);
    app.call("undo", Value::Null);
    assert_eq!(app.background(), before);

    let mut bad = neon.clone();
    bad["radius"] = json!(99);
    assert!(app
        .try_call("preview_generate", json!({ "look": bad }))
        .is_err());
    let scene = json!({ "look": neon, "scene": "desktop", "width": 480, "height": 360 });
    let v = App::new().call("render_look", scene);
    assert_eq!(v["width"], 480, "works without an open document");
}

#[test]
fn the_explorer_bar_is_edited_recolored_and_saved_with_the_style() {
    let dir = temp("explorer");
    let look = themeloom_project::Look::preset("glass").unwrap();
    let mut p = Project::generate("Bar", &look).unwrap();
    let mut shell = ShellStyle {
        resources: ResourceSet::new(),
    };
    shell.set_uifile(&ResId::Id(1), &UiFile::new(UI));
    p.shell.insert("NormalColor".into(), shell);
    let file = dir.join("Bar.msstyles");
    p.export(&file).unwrap();

    let app = App::new();
    let v = app.call("open", json!({ "path": file }));
    assert_eq!(v["schemes"][0]["explorerBar"], true);
    let first = app.explorer_value();
    app.call(
        "set_explorer_value",
        json!({ "scheme": "NormalColor", "section": "taskpane.element#sectionlist",
            "key": "background", "value": "#010203", "index": 1 }),
    );
    let edited = "gradient(argb(0,123,162,231), argb(0,1,2,3), 1)";
    assert_eq!(app.explorer_value(), edited);
    app.call("undo", Value::Null);
    assert_eq!(app.explorer_value(), first);
    app.call(
        "preview_recolor",
        json!({ "scheme": "NormalColor", "targetHue": 0.0 }),
    );
    app.call("commit_preview", Value::Null);
    let red = app.explorer_value();
    assert_ne!(red, first);

    // Next to another style there is no room for the bar, and it is said so.
    let v = app.call("save_style", json!({ "path": dir.join("Red.msstyles") }));
    assert_eq!(v["withoutExplorerBar"], true);
    assert_eq!(v["summary"]["dirty"], true);
    app.call("save_project", json!({ "path": dir.join("red") }));
    app.call("open", json!({ "path": dir.join("red") }));
    assert_eq!(app.explorer_value(), red);
}

#[test]
fn a_theme_is_exported_as_folder_and_zip() {
    let dir = temp("export");
    let app = App::new();
    assert!(app
        .try_call(
            "export_theme",
            json!({ "path": dir.join("x"), "installer": true })
        )
        .is_err());
    app.generate();
    let v = app.call(
        "export_theme",
        json!({ "path": dir.join("folder"), "installer": true }),
    );
    assert_eq!(v["name"], "Test");
    assert!(dir.join("folder/install.cmd").is_file());
    assert!(dir.join("folder/Test/Test.msstyles").is_file());
    app.call(
        "export_theme",
        json!({ "path": dir.join("plain"), "installer": false }),
    );
    assert!(dir.join("plain/Test.theme").is_file());
    assert!(!dir.join("plain/install.cmd").exists());
    let zip = dir.join("Test.zip");
    app.call("export_theme", json!({ "path": zip, "installer": true }));
    assert!(fs::read(&zip).unwrap().starts_with(b"PK"));
    assert_eq!(app.call("summary", Value::Null)["dirty"], true);
}

#[test]
#[ignore = "needs fixture luna.msstyles and luna-normalcolor-shellstyle.dll"]
fn lunas_explorer_bar_as_a_scene() {
    let dir = temp("luna");
    let shell = dir.join("Shell/NormalColor");
    fs::create_dir_all(&shell).unwrap();
    let copy = |from: &str, to: PathBuf| fs::write(to, themeloom_testdata::fixture(from)).unwrap();
    copy("luna.msstyles", dir.join("Luna.msstyles"));
    copy(
        "luna-normalcolor-shellstyle.dll",
        shell.join("shellstyle.dll"),
    );
    let app = App::new();
    let v = app.call("open", json!({ "path": dir.join("Luna.msstyles") }));
    let bars: Vec<&Value> = v["schemes"].as_array().unwrap().iter().collect();
    assert_eq!(bars[0]["explorerBar"], true);
    assert!(bars[1..].iter().all(|s| s["explorerBar"] == false));
    let scene = |scheme: &str| {
        json!({ "scheme": scheme, "size": "NormalSize", "scene": "explorerbar",
            "width": 640, "height": 480 })
    };
    let v = app.call("render", scene("NormalColor"));
    let regions = v["regions"].as_array().unwrap();
    assert!(regions.len() > 10);
    // A click on any of them leads to rules in the inspector.
    for r in regions {
        let args = json!({ "scheme": "NormalColor", "section": r["section"], "state": r["state"] });
        let part = app.call("explorer_part", args);
        assert!(!part["props"].as_array().unwrap().is_empty(), "{r}");
    }
    assert!(app.try_call("render", scene("Homestead")).is_err());
}
