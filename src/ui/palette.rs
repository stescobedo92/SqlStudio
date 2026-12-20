use sql_studio::preferences::Theme;
use warpui::color::ColorU;

#[derive(Clone, Copy)]
pub(super) struct Tone(u32, u32);

impl Tone {
    pub(super) fn color(self, theme: Theme) -> ColorU {
        let rgb = match theme {
            Theme::Light => self.0,
            Theme::Dark => self.1,
        };
        ColorU::from_u32((rgb << 8) | 255)
    }
}

pub(super) const WHITE: Tone = Tone(0xffffff, 0xffffff);
pub(super) const SURFACE: Tone = Tone(0xffffff, 0x171d28);
pub(super) const INK: Tone = Tone(0x202b3d, 0xe4ebf5);
pub(super) const DARK: Tone = Tone(0x182c48, 0x0d121d);
pub(super) const DIM: Tone = Tone(0x53667e, 0xb0bfd4);
pub(super) const GRAY: Tone = Tone(0x8493a8, 0x899ab4);
pub(super) const EDGE: Tone = Tone(0xd8e0ea, 0x364152);
pub(super) const FAINT: Tone = Tone(0xf3f6fa, 0x222b39);
pub(super) const BLUE: Tone = Tone(0x1666c1, 0x80baff);
pub(super) const PRIMARY: Tone = Tone(0x1666c1, 0x1c65b8);
pub(super) const PALE: Tone = Tone(0xe2effe, 0x263e5d);
pub(super) const GREEN: Tone = Tone(0x15814f, 0x61d7a0);
pub(super) const RED: Tone = Tone(0xbc3232, 0xff8b89);
pub(super) const GOLD: Tone = Tone(0xb47a19, 0xeabe70);
pub(super) const PRIMARY_HOT: Tone = Tone(0x0e4b93, 0x235798);
pub(super) const KEYWORD: Tone = Tone(0x124bb8, 0x82baff);
pub(super) const STATUS: Tone = Tone(0x1361a9, 0x184a78);
pub(super) const COMMENT: Tone = Tone(0x19814b, 0x77c698);
pub(super) const CONTROL_HOT: Tone = Tone(0x334c6e, 0x34475f);
pub(super) const MENU_HOT: Tone = Tone(0x385275, 0x2e4057);
pub(super) const FUNCTION: Tone = Tone(0x852394, 0xd9a2ff);
pub(super) const NUMBER: Tone = Tone(0x9e4c14, 0xffc681);
pub(super) const FAILURE: Tone = Tone(0xa73039, 0x863340);
pub(super) const LITERAL: Tone = Tone(0xad2525, 0xffa496);
pub(super) const SCROLLBAR: Tone = Tone(0xb2bfce, 0x596b81);
pub(super) const SELECTION: Tone = Tone(0xbfdcff, 0x315786);
pub(super) const BORDER: Tone = Tone(0xc1cbd8, 0x455571);
pub(super) const INPUT_BORDER: Tone = Tone(0xc5cfda, 0x4c5c72);
pub(super) const SELECTED: Tone = Tone(0xdcecff, 0x223f61);
pub(super) const RUN_HOT: Tone = Tone(0xdff1e6, 0x1a473c);
pub(super) const TABS: Tone = Tone(0xe4eaf2, 0x101622);
pub(super) const GUTTER_EDGE: Tone = Tone(0xe9edf3, 0x2e394a);
pub(super) const TREE_HEADER: Tone = Tone(0xe9eef5, 0x222b3b);
pub(super) const GRID_HEADER: Tone = Tone(0xeaf0f6, 0x283346);
pub(super) const TREE_HOT: Tone = Tone(0xeaf1f9, 0x27344a);
pub(super) const TAB_HOT: Tone = Tone(0xeef3fb, 0x2d3a50);
pub(super) const CURRENT_LINE: Tone = Tone(0xf3f8ff, 0x202c3d);
pub(super) const TOOLBAR: Tone = Tone(0xf6f8fb, 0x1c2433);
pub(super) const GUTTER: Tone = Tone(0xf7f9fc, 0x141b25);
pub(super) const EXPLORER: Tone = Tone(0xf9fbfd, 0x181f2d);
pub(super) const NULL_CELL: Tone = Tone(0xfff6d6, 0x433724);
pub(super) const FIND_MATCH: Tone = Tone(0xfde9a8, 0x5b4a1c);
pub(super) const FIND_CURRENT: Tone = Tone(0xf5b942, 0x9a6a12);
pub(super) const ENV_PRODUCTION: Tone = Tone(0xc62828, 0xc62828);
pub(super) const ENV_TEST: Tone = Tone(0xf2b705, 0xf2b705);
pub(super) const ENV_TEST_TEXT: Tone = Tone(0x2b2100, 0x2b2100);
pub(super) const ENV_DEVELOPMENT: Tone = Tone(0x2e7d32, 0x2e7d32);
pub(super) const OPEN_TRANSACTION: Tone = Tone(0xc2410c, 0xc2410c);
/// Grid editing: a changed cell, a new row and a row marked for deletion.
pub(super) const EDIT_CHANGED: Tone = Tone(0xfff0bf, 0x4d3f12);
pub(super) const EDIT_NEW: Tone = Tone(0xdff5e7, 0x1c3d2a);
pub(super) const EDIT_DELETED: Tone = Tone(0xfde2e2, 0x4d2329);
/// Chart series in a fixed order, never cycled: the dataviz categorical
/// palette, stepped per theme and validated on SURFACE in both themes
/// (adjacent CVD ΔE ≥ 10, normal-vision ΔE ≥ 20). Four light steps sit
/// below 3:1, so values always show in the legend, the readout and the table.
pub(super) const SERIES: [Tone; 8] = [
    Tone(0x257de0, 0x338ced),
    Tone(0xf47230, 0xe76624),
    Tone(0x00b894, 0x00a888),
    Tone(0xf2a600, 0xd28e05),
    Tone(0xee7fac, 0xe24d8b),
    Tone(0x008a17, 0x0aac23),
    Tone(0x6a4ce2, 0x9887ef),
    Tone(0xec4647, 0xeb6263),
];
/// Chart gridlines, one step off the surface, and the zero baseline.
pub(super) const GRIDLINE: Tone = Tone(0xedf1f6, 0x252e3d);
pub(super) const BASELINE: Tone = Tone(0xb9c4d2, 0x51607a);
/// Ask AI review: added and removed lines.
pub(super) const DIFF_ADDED: Tone = Tone(0xe6f5ea, 0x173a2b);
pub(super) const DIFF_REMOVED: Tone = Tone(0xfcebea, 0x47242b);

impl Tone {
    /// This color laid over `under` at `alpha`, as an opaque color, so
    /// overlapping washes never darken where they meet.
    pub(super) fn over(self, under: Tone, alpha: f32, theme: Theme) -> ColorU {
        let (top, base) = (self.color(theme), under.color(theme));
        let mix = |a: u8, b: u8| (f32::from(a) * alpha + f32::from(b) * (1. - alpha)).round() as u8;
        ColorU::new(
            mix(top.r, base.r),
            mix(top.g, base.g),
            mix(top.b, base.b),
            255,
        )
    }
}
