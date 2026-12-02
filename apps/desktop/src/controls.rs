//! Optional shell controls. Create and use on the Slint Win32 event-loop thread.
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState, hotkey::{Code, HotKey, Modifiers}};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent, menu::{Menu, MenuEvent, MenuItem}};

#[derive(Clone, Copy)]
pub enum Command { Start, Stop, Show, Hide, Quit }

pub struct Controls {
    manager: Option<GlobalHotKeyManager>, start_key: Option<HotKey>, stop_key: Option<HotKey>,
    tray: Option<TrayIcon>, items: Vec<(MenuItem, Command)>,
}
impl Controls {
    pub fn new() -> Self {
        let mut result=Self { manager: None, start_key: None, stop_key: None, tray: None, items: Vec::new() };
        TrayIconEvent::set_event_handler(Some(|_| {}));
        match GlobalHotKeyManager::new() {
            Ok(manager) => {
                let start=HotKey::new(Some(Modifiers::CONTROL | Modifiers::SHIFT),Code::F9);
                let stop=HotKey::new(Some(Modifiers::CONTROL | Modifiers::SHIFT),Code::F10);
                match manager.register(start) { Ok(()) => result.start_key=Some(start), Err(e)=>tracing::warn!(%e,"Start hotkey unavailable") }
                match manager.register(stop) { Ok(()) => result.stop_key=Some(stop), Err(e)=>tracing::warn!(%e,"Stop hotkey unavailable") }
                result.manager=Some(manager);
            }
            Err(e)=>tracing::warn!(%e,"Global hotkeys unavailable"),
        }
        if let Err(e)=result.make_tray() { tracing::warn!(%e,"System tray unavailable"); }
        result
    }
    fn make_tray(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let menu=Menu::new();
        let items=[("Show Screen Studio",Command::Show),("Hide to tray",Command::Hide),("Start recording",Command::Start),("Stop & save",Command::Stop),("Exit",Command::Quit)];
        for (label,cmd) in items { let item=MenuItem::new(label,true,None); menu.append(&item)?; self.items.push((item,cmd)); }
        let mut rgba=Vec::with_capacity(32*32*4);
        for y in 0i32..32 { for x in 0i32..32 {
            let d=(2*x-31).pow(2)+(2*y-31).pow(2);
            rgba.extend_from_slice(if d<170 { &[247,85,100,255] } else if d<850 { &[32,52,82,255] } else { &[0,0,0,0] });
        } }
        let icon=Icon::from_rgba(rgba,32,32)?;
        self.tray=Some(TrayIconBuilder::new().with_tooltip("Screen Studio").with_menu(Box::new(menu)).with_icon(icon).build()?);
        Ok(())
    }
    pub fn tray_available(&self)->bool { self.tray.is_some() }
    pub fn description(&self)->String {
        format!("Start: {} | Stop: {} | Tray: {}", if self.start_key.is_some(){"Ctrl+Shift+F9"}else{"unavailable"},if self.stop_key.is_some(){"Ctrl+Shift+F10"}else{"unavailable"},if self.tray_available(){"ready"}else{"unavailable"})
    }
    pub fn commands(&self)->Vec<Command> {
        let mut cmds=Vec::new();
        while let Ok(e)=GlobalHotKeyEvent::receiver().try_recv() {
            if e.state!=HotKeyState::Pressed { continue; }
            if self.start_key.as_ref().is_some_and(|k|k.id()==e.id) { cmds.push(Command::Start); }
            if self.stop_key.as_ref().is_some_and(|k|k.id()==e.id) { cmds.push(Command::Stop); }
        }
        while let Ok(e)=MenuEvent::receiver().try_recv() { for (item,cmd) in &self.items { if item.id()==&e.id { cmds.push(*cmd); } } }
        cmds
    }
    pub fn update(&self,busy:bool,stopping:bool,hidden:bool) {
        for (item,cmd) in &self.items {
            item.set_enabled(match cmd { Command::Start=>!busy,Command::Stop=>busy&&!stopping,Command::Quit=>!busy,Command::Show=>true,Command::Hide=>!hidden });
        }
        if let Some(tray)=&self.tray { let _=tray.set_tooltip(Some(if stopping { "Screen Studio — saving" } else if busy { "Screen Studio — recording session" } else { "Screen Studio — ready" })); }
    }
}
impl Drop for Controls {
    fn drop(&mut self) {
        if let Some(manager)=&self.manager {
            if let Some(key)=self.start_key.take(){let _=manager.unregister(key);}
            if let Some(key)=self.stop_key.take(){let _=manager.unregister(key);}
        }
    }
}
