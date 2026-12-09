//! Who is on the call, read from the call app's window with UI Automation.
//! Only Discord for now: the voice channel you're connected to lists its
//! people in the channel list. Discord shows who is speaking only as a ring
//! drawn on the avatar, which UI Automation doesn't see, so this gives the
//! names, not who said what.

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Participants {
    /// Everyone in the channel but you, when you could be told apart.
    pub others: Vec<String>,
    /// You were found in the list and left out: with one name in `others`,
    /// that is the only other person.
    pub without_me: bool,
}

/// One element of the window, in document order, as the reader needs it.
#[derive(Clone, Debug)]
pub struct Node {
    pub button: bool,
    pub text: bool,
    pub link: bool,
    pub name: String,
    pub class: String,
}

/// Reads Discord's elements, in document order:
/// - the channel list: a link (class `link_`) per channel, then a
///   `voiceUser_` group per person in it, each followed by a button with the
///   person's name, until the next channel;
/// - the user panel, while connected: a link "<channel> / <server>";
/// - the account button (class `accountPopoutButton_`), then texts with
///   your display name and username.
pub fn from_discord(nodes: &[Node]) -> Option<Participants> {
    // The panel's link names the channel you're in; a link in a message could
    // look the same, so it must also match a channel with people in it.
    let (start, _) = nodes.iter().filter(|n| n.link && n.name.contains(" / ")).find_map(|panel| {
        let channel = panel.name.split(" / ").next()?.trim();
        if channel.is_empty() {
            return None;
        }
        let at = nodes.iter().position(|n| n.class.starts_with("link_") && n.name.starts_with(channel))?;
        let people = nodes[at + 1..].iter().take_while(|n| !n.class.starts_with("containerDefault_") && !n.class.starts_with("link_")).any(|n| n.class.starts_with("voiceUser_"));
        people.then_some((at, channel))
    })?;

    let mut me: Vec<String> = Vec::new();
    if let Some(account) = nodes.iter().position(|n| n.class.starts_with("accountPopoutButton_")) {
        me = nodes[account + 1..].iter().filter(|n| n.text && !n.name.trim().is_empty()).take(2).map(|n| n.name.trim().to_lowercase()).collect();
    }

    let mut names: Vec<String> = Vec::new();
    let mut expect = false;
    for n in &nodes[start + 1..] {
        if n.class.starts_with("containerDefault_") || n.class.starts_with("link_") {
            break;
        }
        if n.class.starts_with("voiceUser_") {
            expect = true;
        } else if expect && n.button && !n.name.trim().is_empty() {
            names.push(n.name.trim().to_string());
            expect = false;
        }
    }
    if names.is_empty() {
        return None;
    }
    let before = names.len();
    names.retain(|n| !me.contains(&n.to_lowercase()));
    Some(Participants { without_me: names.len() < before, others: names })
}

/// The people on the call in `app` (the process, lowercase), if it says.
pub fn read(app: &str) -> Option<Participants> {
    if app != "discord.exe" {
        return None;
    }
    let nodes = imp::window_nodes(app)?;
    from_discord(&nodes)
}

#[cfg(windows)]
mod imp {
    use super::Node;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::UI::Accessibility::*;

    /// Every element of the app's main window (not Discord's game overlay).
    pub fn window_nodes(app: &str) -> Option<Vec<Node>> {
        unsafe {
            let init = CoInitializeEx(None, COINIT_MULTITHREADED);
            let out = nodes(app).ok().flatten();
            if init.is_ok() {
                CoUninitialize();
            }
            out
        }
    }

    unsafe fn nodes(app: &str) -> windows::core::Result<Option<Vec<Node>>> {
        let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let all = uia.CreateTrueCondition()?;
        let windows = uia.GetRootElement()?.FindAll(TreeScope_Children, &all)?;
        for i in 0..windows.Length()? {
            let w = windows.GetElement(i)?;
            let pid = w.CurrentProcessId()? as u32;
            if crate::meeting::detect::process_name(pid) != app || w.CurrentName()?.to_string().contains("Overlay") {
                continue;
            }
            let found = w.FindAll(TreeScope_Descendants, &all)?;
            let mut out = Vec::new();
            for j in 0..found.Length()? {
                let e = found.GetElement(j)?;
                let kind = e.CurrentControlType().unwrap_or_default();
                out.push(Node {
                    button: kind == UIA_ButtonControlTypeId,
                    text: kind == UIA_TextControlTypeId,
                    link: kind == UIA_HyperlinkControlTypeId,
                    name: e.CurrentName().map(|s| s.to_string()).unwrap_or_default(),
                    class: e.CurrentClassName().map(|s| s.to_string()).unwrap_or_default(),
                });
            }
            if out.iter().any(|n| n.class.starts_with("voiceUser_")) {
                return Ok(Some(out));
            }
        }
        Ok(None)
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn window_nodes(_app: &str) -> Option<Vec<super::Node>> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(kind: &str, name: &str, class: &str) -> Node {
        Node { button: kind == "button", text: kind == "text", link: kind == "link", name: name.into(), class: class.into() }
    }

    /// Discord's channel list and user panel as UI Automation reads them.
    fn window(me_in_channel: &str) -> Vec<Node> {
        vec![
            n("link", "🔊Lobby (canal de voz), ana, bruno", "link_TNyK"),
            n("group", "", "voiceUser_Y userSmall_Y"),
            n("button", "ana", "focusTarget_E"),
            n("text", "ana", ""),
            n("group", "", "voiceUser_Y"),
            n("button", me_in_channel, "focusTarget_E"),
            n("text", me_in_channel, ""),
            n("item", "Voz", "containerDefault_W"),
            n("link", "Veja docs / guia", ""),
            n("link", "🔊Jogos (canal de voz), carla", "link_TNyK"),
            n("group", "", "voiceUser_Y"),
            n("button", "carla", "focusTarget_E"),
            n("button", "Detalhes de Voz Voz conectada", ""),
            n("link", "🔊Lobby / Meu Servidor", ""),
            n("button", "Gerenciar perfil e status", "accountPopoutButton_g"),
            n("text", "Pedro", ""),
            n("text", "pedro123", ""),
        ]
    }

    #[test]
    fn reads_the_connected_channel_and_leaves_you_out() {
        let p = from_discord(&window("Pedro")).unwrap();
        assert_eq!(p, Participants { others: vec!["ana".into()], without_me: true });
    }

    #[test]
    fn keeps_everyone_when_you_go_by_a_nickname() {
        let p = from_discord(&window("Pedrão")).unwrap();
        assert_eq!(p, Participants { others: vec!["ana".into(), "Pedrão".into()], without_me: false });
    }

    #[test]
    fn nothing_when_not_in_a_voice_channel() {
        let nodes: Vec<Node> = window("Pedro").into_iter().filter(|n| !n.name.contains(" / ")).collect();
        assert_eq!(from_discord(&nodes), None);
    }
}
