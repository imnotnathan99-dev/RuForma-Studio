//! Looks for a newer release on GitHub and hands its download to the phone's browser.
use crate::theme::*;
use egui::*;
use std::sync::Mutex;

const LATEST: &str = "https://api.github.com/repos/imnotnathan99-dev/RuForma-Studio/releases/latest";

#[derive(Clone)]
enum State { Closed, Checking, Latest, New(String, String), Failed(String) }
static STATE: Mutex<State> = Mutex::new(State::Closed);

fn numbers(v: &str) -> Vec<u32> { v.trim_start_matches('v').split('.').map(|n| n.parse().unwrap_or(0)).collect() }

fn ask() -> Result<State, String> {
    let agent = ureq::AgentBuilder::new().user_agent("RuFormaStudio").timeout(std::time::Duration::from_secs(20)).build();
    let text = match agent.get(LATEST).call() {
        Ok(r) => r.into_string().map_err(|e| e.to_string())?,
        Err(ureq::Error::Status(404, _)) => return Err("No public release found yet".into()),
        Err(_) => return Err("Couldn't reach GitHub. Check the internet connection".into()),
    };
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let tag = v["tag_name"].as_str().ok_or("GitHub sent no version")?;
    if numbers(tag) <= numbers(env!("CARGO_PKG_VERSION")) { return Ok(State::Latest); }
    let apk = if cfg!(target_os = "android") { v["assets"].as_array().and_then(|l| l.iter().find(|a| a["name"].as_str().is_some_and(|n| n == "RuForma-Studio.apk"))).and_then(|a| a["browser_download_url"].as_str()) } else { None };
    let url = if cfg!(target_os = "android") { apk.ok_or("The Android APK is not published yet")? } else { v["html_url"].as_str().ok_or("The release has no download")? };
    Ok(State::New(tag.to_string(), url.to_string()))
}

// Separate from the optional manual-check popup, so closing a popup never
// dismisses a mandatory update. Check before opening a project or starting MCP.
#[cfg(target_os="android")]
static GATE:Mutex<State>=Mutex::new(State::Closed);

#[cfg(any(test,target_os="android"))]
fn redirect_version(location:&str)->Option<State>{
    let tag=location.strip_prefix("https://github.com/imnotnathan99-dev/RuForma-Studio/releases/tag/")?;
    let v=tag.strip_prefix('v')?;
    if v.split('.').count()!=3 || v.split('.').any(|n|n.parse::<u32>().is_err()){return None;}
    Some(if numbers(v)>numbers(env!("CARGO_PKG_VERSION")){
        State::New(tag.into(),format!("https://github.com/imnotnathan99-dev/RuForma-Studio/releases/download/{tag}/RuForma-Studio.apk"))
    }else{State::Latest})
}

#[cfg(target_os="android")]
fn required_check()->State{
    // The public release redirect avoids sharing a GitHub API quota on mobile NAT.
    let a=ureq::AgentBuilder::new().redirects(0).timeout(std::time::Duration::from_secs(8)).user_agent("RuFormaStudio").build();
    if let Ok(r)=a.get("https://github.com/imnotnathan99-dev/RuForma-Studio/releases/latest").call(){
        if let Some(s)=r.header("Location").and_then(redirect_version){return s;}
    }
    ask().unwrap_or_else(State::Failed)
}

#[cfg(target_os="android")]
pub(crate) fn locked()->bool{!matches!(*GATE.lock().unwrap(),State::Latest)}

#[cfg(target_os="android")]
pub(crate) fn gate(ctx:&Context,loading:bool)->bool{
    let mut lock=GATE.lock().unwrap();
    if matches!(*lock,State::Closed){
        *lock=State::Checking;
        let wake=ctx.clone();
        std::thread::spawn(move||{
            let state=std::panic::catch_unwind(required_check).unwrap_or_else(|_|State::Failed("Version check interrupted".into()));
            *GATE.lock().unwrap()=state;
            wake.request_repaint();
        });
    }
    let state=lock.clone();
    drop(lock);
    if matches!(state,State::Latest) || (loading && matches!(state,State::Checking)){return false;}
    CentralPanel::default().show(ctx,|_|{});
    egui::Modal::new(Id::new("required-update")).show(ctx,|ui|{
        ui.set_width((ctx.screen_rect().width()-54.).clamp(210.,365.));
        match &state {
            State::New(tag,url)=>{
                ui.heading("Update required");
                ui.label(format!("Install RuForma Studio {tag} to continue. Your saved projects stay on this device."));
                if primary(ui,"Download update").clicked(){crate::mobile::ask(format!("update:{url}"));}
            }
            State::Failed(_)=>{
                ui.heading("Check your connection");
                ui.label("RuForma needs to verify the latest version before opening.");
                if primary(ui,"Retry").clicked(){*GATE.lock().unwrap()=State::Closed;ctx.request_repaint();}
            }
            _=>{ui.spinner();ui.label("Checking for updates…");return;}
        }
        ui.hyperlink_to("Open releases in browser","https://github.com/imnotnathan99-dev/RuForma-Studio/releases/latest");
    });
    true
}

#[test]
fn studio_update_versions(){
    let url="https://github.com/imnotnathan99-dev/RuForma-Studio/releases/tag/";
    assert!(matches!(redirect_version(&format!("{url}v0.0.9")),Some(State::Latest)));
    assert!(matches!(redirect_version(&format!("{url}v999.0.1")),Some(State::New(_,u)) if u.ends_with("/v999.0.1/RuForma-Studio.apk")));
    assert!(redirect_version(&format!("{url}v1.2.3/other")).is_none());
}

pub(crate) fn check(ctx: &Context) {
    *STATE.lock().unwrap() = State::Checking;
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let found = ask().unwrap_or_else(State::Failed);
        let mut s = STATE.lock().unwrap();
        // Closed while still looking: stay closed.
        #[cfg(target_os="android")]
        if matches!(found,State::New(..)){*GATE.lock().unwrap()=found.clone();}
        if !matches!(*s, State::Closed) { *s = found; }
        drop(s);
        ctx.request_repaint();
    });
}

pub(crate) fn window(ctx: &Context) {
    let state = STATE.lock().unwrap().clone();
    if matches!(state, State::Closed) { return; }
    let mut open = true;
    Window::new(RichText::new("Update").font(bold(16.0))).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).open(&mut open).show(ctx, |ui| {
        ui.set_width(300.0);
        ui.label(format!("You have version {}", env!("CARGO_PKG_VERSION")));
        match &state {
            State::Checking => { ui.label(RichText::new("Checking...").color(DIM)); }
            State::Latest => { ui.label(RichText::new("That is the latest one.").color(DIM)); }
            State::Failed(e) => { ui.label(RichText::new(e).color(DIM)); }
            State::New(tag, url) => {
                ui.label(format!("{tag} is ready."));
                if primary(ui, "Download update").clicked() {
                    #[cfg(target_os = "android")]
                    crate::mobile::ask(format!("update:{url}"));
                    #[cfg(not(target_os = "android"))]
                    ctx.open_url(OpenUrl { url: url.clone(), new_tab: true });
                }
                ui.label(RichText::new(if cfg!(target_os = "android") { "Save your work first. Confirm installation when Android asks." } else { "Open the release to install the update." }).color(DIM));
            }
            State::Closed => {}
        }
    });
    if !open { *STATE.lock().unwrap() = State::Closed; }
}
