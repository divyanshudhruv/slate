/// Position a popup in screen pixels, not inside the member's client bounds.
pub fn clamp_popup(
    at: (i32, i32),
    size: (i32, i32),
    work: (i32, i32, i32, i32),
) -> (i32, i32, i32, i32) {
    let (left, top, right, bottom) = work;
    let w = size.0.clamp(1, (right - left).max(1));
    let h = size.1.clamp(1, (bottom - top).max(1));
    (
        at.0.clamp(left, (right - w).max(left)),
        at.1.clamp(top, (bottom - h).max(top)),
        w,
        h,
    )
}

/// Only modal in-host dialogs need to hide the member. Native menus and previews never do.
pub fn blocks_member(dialog: bool, renaming: bool, saved_prompt: bool) -> bool {
    dialog || renaming || saved_prompt
}

#[cfg(test)]
mod tests {
    use super::{blocks_member, clamp_popup};

    #[test]
    fn menus_and_previews_do_not_hide_the_active_member() {
        assert!(!blocks_member(false, false, false));
        assert!(blocks_member(true, false, false));
        assert!(blocks_member(false, true, false));
        assert!(blocks_member(false, false, true));
    }

    #[test]
    fn popup_can_extend_beyond_the_host_but_not_the_work_area() {
        assert_eq!(
            clamp_popup((1900, 100), (300, 400), (0, 0, 1920, 1080)),
            (1620, 100, 300, 400)
        );
    }

    #[test]
    fn popup_fits_a_small_secondary_monitor_with_negative_coordinates() {
        assert_eq!(
            clamp_popup((-1300, 700), (500, 1000), (-1280, 0, 0, 720)),
            (-1280, 0, 500, 720)
        );
    }
}
