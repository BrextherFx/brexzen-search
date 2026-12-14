use std::collections::HashMap;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CommandSection {
    App,
    File,
    Edit,
    View,
    Tabs,
    Spaces,
    Profiles,
    Bookmarks,
    History,
}

impl std::fmt::Display for CommandSection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct BrowserCommand {
    pub id: &'static str,
    pub title: &'static str,
    pub section: CommandSection,
    pub default_shortcut: &'static str,
}

pub const COMMANDS: &[BrowserCommand] = &[
    // App
    BrowserCommand { id: "app.settings", title: "Settings…", section: CommandSection::App, default_shortcut: "Ctrl+," },
    BrowserCommand { id: "app.passwords", title: "Passwords…", section: CommandSection::App, default_shortcut: "Ctrl+Shift+Y" },
    BrowserCommand { id: "about.notes", title: "What's New…", section: CommandSection::App, default_shortcut: "" },
    BrowserCommand { id: "about.feedback", title: "Send Feedback…", section: CommandSection::App, default_shortcut: "" },
    BrowserCommand { id: "app.quit", title: "Quit Brexzen Search", section: CommandSection::App, default_shortcut: "Ctrl+Q" },

    // File
    BrowserCommand { id: "file.newTab", title: "New Tab", section: CommandSection::File, default_shortcut: "Ctrl+T" },
    BrowserCommand { id: "file.newPrivateTab", title: "New Private Tab", section: CommandSection::File, default_shortcut: "Ctrl+Shift+N" },
    BrowserCommand { id: "file.newWindow", title: "New Window", section: CommandSection::File, default_shortcut: "Ctrl+N" },
    BrowserCommand { id: "file.openAddress", title: "Open Location…", section: CommandSection::File, default_shortcut: "Ctrl+L" },
    BrowserCommand { id: "file.openFile", title: "Open File…", section: CommandSection::File, default_shortcut: "Ctrl+O" },
    BrowserCommand { id: "file.closeTab", title: "Close Tab", section: CommandSection::File, default_shortcut: "Ctrl+W" },
    BrowserCommand { id: "file.closeWindow", title: "Close Window", section: CommandSection::File, default_shortcut: "Ctrl+Shift+W" },
    BrowserCommand { id: "file.reopen", title: "Reopen Closed Tab", section: CommandSection::File, default_shortcut: "Ctrl+Shift+T" },
    BrowserCommand { id: "file.exportPDF", title: "Export as PDF…", section: CommandSection::File, default_shortcut: "" },
    BrowserCommand { id: "file.print", title: "Print…", section: CommandSection::File, default_shortcut: "Ctrl+P" },
    BrowserCommand { id: "file.import", title: "Bring Things Over…", section: CommandSection::File, default_shortcut: "" },
    BrowserCommand { id: "file.exportSpaces", title: "Export Spaces…", section: CommandSection::File, default_shortcut: "" },
    BrowserCommand { id: "file.stopAgent", title: "Stop Agent", section: CommandSection::File, default_shortcut: "Ctrl+Alt+." },

    // Edit
    BrowserCommand { id: "edit.copyCleanLink", title: "Copy Clean Link", section: CommandSection::Edit, default_shortcut: "Ctrl+Shift+C" },
    BrowserCommand { id: "edit.find", title: "Find on Page…", section: CommandSection::Edit, default_shortcut: "Ctrl+F" },
    BrowserCommand { id: "edit.findNext", title: "Find Next", section: CommandSection::Edit, default_shortcut: "Ctrl+G" },
    BrowserCommand { id: "edit.findPrevious", title: "Find Previous", section: CommandSection::Edit, default_shortcut: "Ctrl+Shift+G" },

    // View
    BrowserCommand { id: "view.reload", title: "Reload Page", section: CommandSection::View, default_shortcut: "Ctrl+R" },
    BrowserCommand { id: "view.reloadOrigin", title: "Reload Page From Origin", section: CommandSection::View, default_shortcut: "Ctrl+Shift+R" },
    BrowserCommand { id: "view.back", title: "Back", section: CommandSection::View, default_shortcut: "Alt+Left" },
    BrowserCommand { id: "view.forward", title: "Forward", section: CommandSection::View, default_shortcut: "Alt+Right" },
    BrowserCommand { id: "view.zoomIn", title: "Zoom In", section: CommandSection::View, default_shortcut: "Ctrl++" },
    BrowserCommand { id: "view.zoomOut", title: "Zoom Out", section: CommandSection::View, default_shortcut: "Ctrl+-" },
    BrowserCommand { id: "view.actualSize", title: "Actual Size", section: CommandSection::View, default_shortcut: "Ctrl+0" },
    BrowserCommand { id: "view.sidebar", title: "Hide Sidebar or Tab Bar", section: CommandSection::View, default_shortcut: "Ctrl+S" },
    BrowserCommand { id: "view.sitePanel", title: "Open in Side Panel", section: CommandSection::View, default_shortcut: "Ctrl+Alt+S" },
    BrowserCommand { id: "view.reader", title: "Reading Mode", section: CommandSection::View, default_shortcut: "Ctrl+Shift+E" },
    BrowserCommand { id: "view.summarize", title: "Summarize Page", section: CommandSection::View, default_shortcut: "" },
    BrowserCommand { id: "view.ask", title: "Ask About This Page…", section: CommandSection::View, default_shortcut: "Ctrl+Shift+A" },
    BrowserCommand { id: "view.float", title: "Float Video", section: CommandSection::View, default_shortcut: "Ctrl+Shift+P" },
    BrowserCommand { id: "view.capture", title: "Capture…", section: CommandSection::View, default_shortcut: "Ctrl+Shift+X" },
    BrowserCommand { id: "view.dusk", title: "Darken This Site", section: CommandSection::View, default_shortcut: "Ctrl+Shift+D" },
    BrowserCommand { id: "view.duskPause", title: "Pause Darkening Everywhere", section: CommandSection::View, default_shortcut: "Ctrl+Alt+Shift+D" },
    BrowserCommand { id: "view.style", title: "Edit Site Style…", section: CommandSection::View, default_shortcut: "" },
    BrowserCommand { id: "view.hidden", title: "Hide Elements…", section: CommandSection::View, default_shortcut: "" },
    BrowserCommand { id: "view.inspector", title: "Developer Tools", section: CommandSection::View, default_shortcut: "F12" },
    BrowserCommand { id: "view.console", title: "JavaScript Console", section: CommandSection::View, default_shortcut: "Ctrl+Shift+J" },
    BrowserCommand { id: "view.developerMode", title: "Developer Mode for Site", section: CommandSection::View, default_shortcut: "Ctrl+Alt+Shift+I" },
    BrowserCommand { id: "view.foldGroups", title: "Fold All Groups", section: CommandSection::View, default_shortcut: "" },
    BrowserCommand { id: "view.unfoldGroups", title: "Unfold All Groups", section: CommandSection::View, default_shortcut: "" },
    BrowserCommand { id: "view.fullScreen", title: "Toggle Full Screen", section: CommandSection::View, default_shortcut: "F11" },

    // Tabs
    BrowserCommand { id: "tabs.search", title: "Search Tabs", section: CommandSection::Tabs, default_shortcut: "Ctrl+K" },
    BrowserCommand { id: "tabs.next", title: "Next Tab", section: CommandSection::Tabs, default_shortcut: "Ctrl+PageDown" },
    BrowserCommand { id: "tabs.previous", title: "Previous Tab", section: CommandSection::Tabs, default_shortcut: "Ctrl+PageUp" },
    BrowserCommand { id: "tabs.recent", title: "Switch to Recent Tab", section: CommandSection::Tabs, default_shortcut: "Ctrl+Tab" },
    BrowserCommand { id: "tabs.duplicate", title: "Duplicate Tab", section: CommandSection::Tabs, default_shortcut: "" },
    BrowserCommand { id: "tabs.sleep", title: "Put Tab to Sleep", section: CommandSection::Tabs, default_shortcut: "" },
    BrowserCommand { id: "tabs.pin", title: "Pin / Unpin Tab", section: CommandSection::Tabs, default_shortcut: "" },
    BrowserCommand { id: "tabs.mute", title: "Mute / Unmute Tab", section: CommandSection::Tabs, default_shortcut: "Ctrl+M" },
    BrowserCommand { id: "tabs.rename", title: "Rename Tab", section: CommandSection::Tabs, default_shortcut: "" },
    BrowserCommand { id: "tabs.copyAddress", title: "Copy Address", section: CommandSection::Tabs, default_shortcut: "" },
    BrowserCommand { id: "tabs.copyMarkdown", title: "Copy as Markdown Link", section: CommandSection::Tabs, default_shortcut: "" },
    BrowserCommand { id: "tabs.split", title: "Split Current Page", section: CommandSection::Tabs, default_shortcut: "Ctrl+Alt+N" },
    BrowserCommand { id: "tabs.focusLeftPane", title: "Focus Left Page", section: CommandSection::Tabs, default_shortcut: "Ctrl+Alt+Left" },
    BrowserCommand { id: "tabs.focusRightPane", title: "Focus Right Page", section: CommandSection::Tabs, default_shortcut: "Ctrl+Alt+Right" },
    BrowserCommand { id: "tabs.focusOtherPane", title: "Focus Other Page", section: CommandSection::Tabs, default_shortcut: "" },
    BrowserCommand { id: "tabs.swapSplit", title: "Swap Split Pages", section: CommandSection::Tabs, default_shortcut: "" },
    BrowserCommand { id: "tabs.separateSplit", title: "Separate Split Tabs", section: CommandSection::Tabs, default_shortcut: "" },
    BrowserCommand { id: "tabs.closeOthers", title: "Close Other Tabs", section: CommandSection::Tabs, default_shortcut: "" },

    // Spaces & Profiles
    BrowserCommand { id: "spaces.new", title: "New Space", section: CommandSection::Spaces, default_shortcut: "" },
    BrowserCommand { id: "spaces.next", title: "Next Space", section: CommandSection::Spaces, default_shortcut: "Ctrl+Alt+Down" },
    BrowserCommand { id: "spaces.previous", title: "Previous Space", section: CommandSection::Spaces, default_shortcut: "Ctrl+Alt+Up" },
    BrowserCommand { id: "profiles.previous", title: "Previous Profile", section: CommandSection::Profiles, default_shortcut: "" },

    // Bookmarks & History
    BrowserCommand { id: "bookmarks.add", title: "Add Bookmark…", section: CommandSection::Bookmarks, default_shortcut: "Ctrl+Shift+B" },
    BrowserCommand { id: "bookmarks.show", title: "Show Bookmarks…", section: CommandSection::Bookmarks, default_shortcut: "Ctrl+Alt+B" },
    BrowserCommand { id: "bookmarks.bar", title: "Show Bookmarks Bar", section: CommandSection::Bookmarks, default_shortcut: "Ctrl+B" },
    BrowserCommand { id: "history.show", title: "Show History", section: CommandSection::History, default_shortcut: "Ctrl+H" },
    BrowserCommand { id: "history.archive", title: "Archived Tabs…", section: CommandSection::History, default_shortcut: "" },
    BrowserCommand { id: "history.downloads", title: "Downloads", section: CommandSection::History, default_shortcut: "Ctrl+J" },
    BrowserCommand { id: "history.clearData", title: "Clear Browsing Data…", section: CommandSection::History, default_shortcut: "Ctrl+Shift+Delete" },
];

pub struct CommandRegistry;

impl CommandRegistry {
    pub fn all() -> &'static [BrowserCommand] {
        COMMANDS
    }

    pub fn build_effective_shortcuts(
        overrides: Option<&HashMap<String, String>>,
    ) -> HashMap<String, String> {
        let mut map: HashMap<String, String> = COMMANDS
            .iter()
            .map(|c| (c.id.to_string(), c.default_shortcut.to_string()))
            .collect();
        if let Some(ovr) = overrides {
            for (k, v) in ovr {
                map.insert(k.clone(), v.clone());
            }
        }
        map
    }
}
