//! Packed API 4 lifecycle, real replay-time and gameplay acceptance tests.
//! Add `#[cfg(test)] mod aesthetics_acceptance;` to src/plug/mod.rs in a test
//! checkout and copy this file to src/plug/aesthetics_acceptance.rs.
use super::*;
const MENU: Place = Place { game: false, online: false, level: 2, between: true };

fn installed(name: &str) -> (Plugins, Cfg, PathBuf) {
    let dir = std::env::temp_dir().join(format!("rcl-aesthetics-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let package = std::fs::read(std::env::var("RCL_AESTHETICS").expect("RCL_AESTHETICS package path")).unwrap();
    std::fs::write(dir.join("modern-ui.rclp"), package).unwrap();
    let mut cfg = Cfg::new();
    cfg.set("RCL_PLUGINS_ON", "modern-ui");
    let mut plugins = Plugins::at(dir.clone(), &cfg);
    plugins.snap = Rc::new(Snap { width: 1920.0, fps: 60, ..Default::default() });
    plugins.settle(MENU);
    let p = &plugins.all[plugins.find("modern-ui").unwrap()];
    assert!(p.running, "{}", p.why);
    assert!(!p.host.info.may("web") && !p.host.info.may("credentials"));
    (plugins, cfg, dir)
}

#[test]
#[ignore = "requires a packaged modern-ui.rclp in RCL_AESTHETICS"]
fn aesthetics_exit_disable_and_reenable_keep_the_plugin() {
    let _one = one();
    let (mut p, mut cfg, dir) = installed("lifecycle");
    for page in ["", "help", "cameras", "walls"] {
        assert!(!p.page("modern-ui", page).unwrap().is_empty());
        assert!(p.runs("modern-ui"), "closing a page does not disable or remove it");
    }
    let i = p.find("modern-ui").unwrap();
    let menus = String::from_utf8(p.all[i].files["menus.txt"].clone()).unwrap();
    crate::menu::lay(&menus);
    let settings=crate::menu::Menu::build("mui_settings",&cfg,false,false);
    assert!(settings.items.iter().any(|i| i.kind.name()=="plugins"));
    let pause=crate::menu::Menu::build("main",&cfg,true,false);
    assert!(!pause.items.iter().any(|i| i.kind.name()=="plugins"));
    crate::menu::lay("");
    p.switch("modern-ui", false, &mut cfg);
    p.settle(MENU);
    assert!(!p.runs("modern-ui") && p.find("modern-ui").is_some());
    assert!(dir.join("modern-ui.rclp").exists());
    assert!(p.all[i].host.replaces.is_empty());
    p.switch("modern-ui", true, &mut cfg);
    p.settle(MENU);
    assert!(p.runs("modern-ui"));
    p.quit();
    drop(p);
    let mut p = Plugins::at(dir.clone(), &cfg);
    p.snap = Rc::new(Snap { width: 1440.0, fps: 60, ..Default::default() });
    p.settle(MENU);
    assert!(p.runs("modern-ui"), "enabled state survives a clean restart");
    p.quit();
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "requires a packaged modern-ui.rclp in RCL_AESTHETICS"]
fn aesthetics_menu_animation_and_gameplay_stay_within_host_limits() {
    let _one = one();
    let (mut p, _, dir) = installed("drawing");
    for frame in 0..4800 {
        Rc::make_mut(&mut p.snap).clock=frame as f64/60.0;
        Rc::make_mut(&mut p.snap).motion=true;
        Rc::make_mut(&mut p.snap).scale=1.0;
        Rc::make_mut(&mut p.snap).menu="main".into();
        if frame % 60 == 0 { p.every(c"on_tick", &[]); }
        let draws = p.draw(c"on_frame_menu");
        assert!(!draws.is_empty(), "frame {frame}: {}", p.all[0].why);
        p.frame();
        assert!(p.runs("modern-ui"), "frame {frame}: {}", p.all[0].why);
    }
    p.snap = Rc::new(Snap { time: Some(1.0), width: 1440.0, fps: 60,
        me: Some(Me { name: "Test Player".into(), alive: true, speed: 50.0,
            rubber: 0.4, rubber_max: 5.0, brakes: 0.8, ..Default::default() }),
        shows: vec!["HUD", "SPEED", "RUBBER", "BRAKE", "SCORE", "ALIVE", "PING", "FPS", "TIME"],
        ..Default::default() });
    for _ in 0..240 {
        assert!(!p.draw(c"on_frame_hud").is_empty());
        assert!(p.draw(c"on_frame_menu").is_empty());
        p.frame();
    }
    assert!(!p.replaces("scores"), "native team and match scores remain authoritative");
    assert!(p.runs("modern-ui"), "{}", p.all[0].why);
    p.quit();
    std::fs::remove_dir_all(dir).unwrap();
}
