//! Picks one image out of an `.ico` file (ART-01's tray icons are embedded in the agent).
//! Platform-independent: the bytes come from our own assets, but the parser still bounds every
//! read, so a broken file yields `None`, never a panic.

/// The image of `ico` for a `size`-pixel icon: the smallest entry at least that large, or the
/// largest one. Returns the entry's bytes (PNG or BMP, as `CreateIconFromResourceEx` takes them).
pub fn pick(ico: &[u8], size: u32) -> Option<&[u8]> {
    let u16_at = |i: usize| Some(u16::from_le_bytes(ico.get(i..i + 2)?.try_into().ok()?));
    let u32_at = |i: usize| Some(u32::from_le_bytes(ico.get(i..i + 4)?.try_into().ok()?));
    if u16_at(0)? != 0 || u16_at(2)? != 1 {
        return None;
    }
    let mut best: Option<(u32, usize, usize)> = None;
    for i in 0..usize::from(u16_at(4)?) {
        let e = 6 + 16 * i;
        // A width byte of 0 means 256.
        let w = match ico.get(e)? {
            0 => 256,
            w => u32::from(*w),
        };
        let (len, off) = (u32_at(e + 8)? as usize, u32_at(e + 12)? as usize);
        ico.get(off..off.checked_add(len)?)?;
        let better = match best {
            None => true,
            Some((b, _, _)) if b < size => w > b,
            Some((b, _, _)) => w >= size && w < b,
        };
        if better {
            best = Some((w, off, len));
        }
    }
    let (_, off, len) = best?;
    ico.get(off..off + len)
}

#[cfg(test)]
mod tests {
    use super::pick;

    const ICO: &[u8] = include_bytes!("../../../assets/icons/tray-active-dark.ico");

    fn width(img: &[u8]) -> u32 {
        // PNG IHDR width, big-endian at byte 16.
        u32::from_be_bytes(img[16..20].try_into().unwrap())
    }

    #[test]
    fn picks_the_smallest_entry_that_fits() {
        assert_eq!(width(pick(ICO, 16).unwrap()), 16);
        assert_eq!(width(pick(ICO, 20).unwrap()), 20);
        assert_eq!(width(pick(ICO, 30).unwrap()), 32);
        assert_eq!(width(pick(ICO, 64).unwrap()), 256);
        assert_eq!(width(pick(ICO, 999).unwrap()), 256);
    }

    #[test]
    fn broken_files_give_none() {
        assert!(pick(&[], 16).is_none());
        assert!(pick(&ICO[..20], 16).is_none(), "entry past the end");
        let mut bad = ICO.to_vec();
        bad[6 + 12] = 0xff; // first entry's offset far past the end
        bad[6 + 13] = 0xff;
        assert!(pick(&bad, 16).is_none());
        let mut not_ico = ICO.to_vec();
        not_ico[2] = 2; // cursor file
        assert!(pick(&not_ico, 16).is_none());
        for n in 0..ICO.len().min(400) {
            let _ = pick(&ICO[..n], 16);
        }
    }
}
