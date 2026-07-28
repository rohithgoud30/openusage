use gtk4::gdk;

const ANTIGRAVITY: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/antigravity.png"));
const CLAUDE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/claude.png"));
const CODEX: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/codex.png"));
const COPILOT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/copilot.png"));
const CURSOR: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/cursor.png"));
const DEVIN: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/devin.png"));
const GROK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/grok.png"));
const OPENCODE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/opencode.png"));
const OPENROUTER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/openrouter.png"));
const OPENUSAGE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/openusage.png"));
const ZAI: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/zai.png"));

pub(crate) fn embedded_icon_png(provider_id: &str) -> Option<&'static [u8]> {
    let png: &'static [u8] = match provider_id {
        "antigravity" => ANTIGRAVITY,
        "claude" => CLAUDE,
        "codex" => CODEX,
        "copilot" => COPILOT,
        "cursor" => CURSOR,
        "devin" => DEVIN,
        "grok" => GROK,
        "opencode" => OPENCODE,
        "openrouter" => OPENROUTER,
        "openusage" => OPENUSAGE,
        "zai" => ZAI,
        _ => return None,
    };
    Some(png)
}

pub fn provider_icon_texture(provider_id: &str) -> Option<gdk::Texture> {
    let png = embedded_icon_png(provider_id)?;
    match gdk::Texture::from_bytes(&glib::Bytes::from_static(png)) {
        Ok(texture) => Some(texture),
        Err(error) => {
            eprintln!("Could not decode embedded {provider_id} provider icon: {error}");
            None
        }
    }
}
