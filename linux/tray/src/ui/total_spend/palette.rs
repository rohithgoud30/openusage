use gtk4::gdk;

const FALLBACK: [u32; 4] = [0x34C759, 0x5856D6, 0xFF2D55, 0xA2845E];

pub(super) fn provider_color(provider_id: &str) -> gdk::RGBA {
    let dark = libadwaita::StyleManager::default().is_dark();
    let value = match provider_id {
        "claude" => 0xDE7356,
        "codex" => 0x10A37F,
        "grok" if dark => 0x98989D,
        "grok" => 0x8E8E93,
        "opencode" if dark => 0xAEAEB2,
        "opencode" => 0x6E6E73,
        _ => FALLBACK[stable_palette_index(provider_id)],
    };
    rgba_from_hex(value)
}

fn stable_palette_index(provider_id: &str) -> usize {
    let hash = provider_id.bytes().fold(0_u16, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(u16::from(byte))
    });
    usize::from(hash) % FALLBACK.len()
}

fn rgba_from_hex(value: u32) -> gdk::RGBA {
    gdk::RGBA::new(
        ((value >> 16) & 0xff) as f32 / 255.0,
        ((value >> 8) & 0xff) as f32 / 255.0,
        (value & 0xff) as f32 / 255.0,
        1.0,
    )
}

#[cfg(test)]
mod tests {
    use super::stable_palette_index;

    #[test]
    fn fallback_palette_index_is_stable() {
        assert_eq!(stable_palette_index("new-provider"), 2);
        assert_eq!(stable_palette_index("new-provider"), 2);
    }
}
