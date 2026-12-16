//! presentation backends

#[cfg(feature = "opengl")]
pub mod gl;
#[cfg(feature = "vulkan")]
pub mod vulkan;
#[cfg(feature = "vulkan")]
mod vulkan_overlay;

/// one screen's pixels, already converted to straight RGBA8, or where they are on the GPU, for a presenter sharing the renderer's device
pub struct ScreenImage<'a> {
    pub width: u32,
    pub height: u32,
    pub pixels: &'a [u8],
    pub gpu: Option<GpuScreen>,
}

impl ScreenImage<'_> {
    pub fn is_empty(&self) -> bool {
        self.width == 0 || self.height == 0 || (self.pixels.is_empty() && self.gpu.is_none())
    }
}

/// a screen's picture upright in one of the renderer's images, in the general layout,
/// the Vulkan presenter draws straight from it when both share a device
#[derive(Debug, Clone, Copy)]
pub struct GpuScreen {
    #[cfg(feature = "vulkan")]
    pub(crate) view: ash::vk::ImageView,
    /// where the screen's pixels lie in the image as texture coords, the corner and the size,
    /// then the corners inset by half a texel, filtering stays inside those
    pub(crate) area: [f32; 4],
    pub(crate) bounds: [f32; 4],
}

/// what's drawn over the screens, a UI, as textured triangles in window pixels
#[derive(Default)]
pub struct Overlay {
    /// textures to make or change before drawing
    pub textures: Vec<OverlayTexture>,
    pub meshes: Vec<OverlayMesh>,
    /// textures that go away once this frame is drawn
    pub free: Vec<u64>,
}

/// pixels for a texture of the overlay
pub struct OverlayTexture {
    pub id: u64,
    /// where the pixels go in a texture that exists, none to make it fresh at this size
    pub offset: Option<[u32; 2]>,
    pub size: [u32; 2],
    /// RGBA, premultiplied by alpha, in sRGB
    pub pixels: Vec<u8>,
    /// filtered when scaled, instead of nearest
    pub linear: bool,
}

/// one corner of an overlay triangle
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct OverlayVertex {
    /// window pixels from the top left
    pub position: [f32; 2],
    pub uv: [f32; 2],
    /// premultiplied sRGB
    pub color: [u8; 4],
}

/// triangles of the overlay sharing a texture and a clip
pub struct OverlayMesh {
    pub texture: u64,
    /// the part of the window they may draw in, left, top, right, bottom
    pub clip: [u32; 4],
    pub vertices: Vec<OverlayVertex>,
    pub indices: Vec<u32>,
}

/// where a screen goes in the window, in pixels from the top left
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// where the fused single-screen HUD sits over the main screen
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HudCorner {
    /// Right side positioned below top zone-name banners (y >= 14%) and above bottom dialogues/HP-MP bars
    #[default]
    MiddleRight,
    TopRight,
    TopLeft,
    BottomRight,
    BottomLeft,
    /// Free user-positioned HUD using normalized custom_x / custom_y sliders (0.0..=1.0)
    Custom,
}

/// Exact context state of Digimon World Re:Digitize Decode's bottom screen, read directly
/// from the game's `CampObjectManager` in 3DS RAM (`0x0052672C`, 0.00 ms GPU cost, 0 flicker).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BottomMode {
    /// Dialogues, cutscenes, loading, title screen (no bottom UI active)
    #[default]
    Empty,
    /// Overworld exploration with Area Map active (`camp::cf::TopMenu` + `CFTopMapSlot`)
    Exploration,
    /// Overworld exploration with Digitter feed active (`camp::cf::TopMenu` + `CFTopLogSlot`)
    ExplorationDigitter,
    /// Battle screen (`camp::battle::BattleMenu`)
    Combat,
    /// ITEM LIST inventory grid (`camp::cf::ItemMenu` or `camp::battle::BattleItemMenu`)
    Items,
    /// Digivice 3x3 menu & split-screen submenus (Skill, Digimon, Tamer, Mail, Map, Library, etc.)
    Digivice,
    /// Full-bottom menus where top screen is only decorative gears (System, Settings, Save/Load, Shops)
    CenterMenu,
    /// Any other active touch UI (choices, questions, gym, clinic, minigames)
    Other,
}

/// which regions of the bottom screen are fused onto the main screen in MergedHud mode
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HudCrop {
    /// Native PC Custom HUD: hides 3DS box in exploration (shows tiny optional Area Map radar + native PC bar),
    /// and automatically shows the full unbroken panel in Combat & Digivice Menus!
    #[default]
    CustomPc,
    /// full bottom screen (with whole-screen dialogue auto-hide)
    SmartFull,
    /// splits bottom screen into 2 PC widgets: Minimap/Status in corner + Digivice sidebar
    WidgetsSplit,
    /// upper minimap / battle orders region only
    MinimapOnly,
    /// left Digivice vertical column only
    OrdersBar,
}

/// live configuration for the single-screen HUD fusion overlay
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HudSettings {
    pub corner: HudCorner,
    pub crop: HudCrop,
    /// width fraction relative to top screen width (0.18..=0.55)
    pub scale: f32,
    /// opacity of visible HUD content (0.20..=1.0)
    pub opacity: f32,
    /// transparently auto-hide empty blue digital-grid wallpaper & black voids
    pub hide_blue_bg: bool,
    /// show tiny cropped Area Map radar in top-right during exploration (CustomPc mode)
    pub show_minimap: bool,
    /// normalized X/Y placement (0.0..=1.0) when corner == HudCorner::Custom
    pub custom_x: f32,
    pub custom_y: f32,
}

impl Default for HudSettings {
    fn default() -> Self {
        Self {
            corner: HudCorner::MiddleRight,
            crop: HudCrop::CustomPc,
            scale: 0.35,
            opacity: 0.92,
            hide_blue_bg: true,
            show_minimap: true,
            custom_x: 1.0,
            custom_y: 0.28,
        }
    }
}

/// a placed slice of the bottom screen, with its normalized UV sub-rectangle [u0, v0, u_w, v_h]
/// and shader visibility mode (0.0 = always, 1.0 = auto-hide empty, 2.0 = exploration radar only, 3.0 = menu/combat only)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BottomRegion {
    pub viewport: Viewport,
    pub uv: [f32; 4],
    pub key_mode: f32,
}

/// how the screens are arranged in the window
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScreenLayout {
    /// the top screen over the bottom one, like on the console
    #[default]
    Stacked,
    /// next to each other, the top screen on the left
    SideBySide,
    /// the top screen alone
    TopOnly,
    /// the bottom screen alone
    BottomOnly,
    /// the top screen big, the bottom one small at its lower right
    LargeTop,
    /// single-screen PC fusion: top screen fills 100%, bottom screen composited as a translucent HUD in lower-right
    MergedHud,
    /// single-screen PC fusion: top screen fills 100%, bottom screen expanded & centered over it for menus/touch
    MergedFocus,
}

/// the orientation of both screens, north is up
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScreenOrientation {
    #[default]
    North,
    East,
    South,
    West,
}

impl ScreenOrientation {
    pub fn is_portrait(&self) -> bool {
        *self == Self::East || *self == Self::West
    }

    /// clockwise rotation in degrees
    pub(crate) fn clockwise_angle(&self) -> i32 {
        match self {
            ScreenOrientation::North => 0,
            ScreenOrientation::East => 90,
            ScreenOrientation::South => 180,
            ScreenOrientation::West => 270,
        }
    }
}

/// how the screens' pixels are drawn when scaled to the window
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScreenFilter {
    /// blended between pixels
    #[default]
    Smooth,
    /// whole pixels kept sharp and blended only where two meet, so a screen scaled by an odd amount stays crisp w/o stairs
    Sharp,
    /// every pixel a square of the nearest one
    Pixels,
}

impl ScreenFilter {
    /// the number the present shaders know it by
    pub(crate) fn mode(self) -> i32 {
        match self {
            ScreenFilter::Smooth => 0,
            ScreenFilter::Pixels => 1,
            ScreenFilter::Sharp => 2,
        }
    }
}

impl ScreenLayout {
    /// the size the screens take up together at the console's res, w/ the top screen top_width wide
    pub fn size(self, top_width: f32) -> (u32, u32) {
        let (width, height) = self.size_f(top_width);
        (width.ceil() as u32, height as u32)
    }

    fn size_f(self, top_width: f32) -> (f32, f32) {
        match self {
            ScreenLayout::Stacked => (top_width.max(320.0), 480.0),
            ScreenLayout::SideBySide => (top_width + 320.0, 240.0),
            ScreenLayout::TopOnly | ScreenLayout::MergedHud | ScreenLayout::MergedFocus => (top_width, 240.0),
            ScreenLayout::BottomOnly => (320.0, 240.0),
            ScreenLayout::LargeTop => (top_width + LARGE_TOP_BOTTOM.0 as f32, 240.0),
        }
    }

    /// blending parameters (opacity, key_mode) for drawing a screen in this layout
    /// key_mode: 0.0 = opaque/solid frame, 1.0 = smart dark + blue-grid chroma-key transparency (no box border)
    pub fn blend_params(self, shown: Shown, hud: HudSettings) -> (f32, f32) {
        match (self, shown) {
            (ScreenLayout::MergedHud, Shown::Bottom) => (
                hud.opacity.clamp(0.15, 1.0),
                if hud.hide_blue_bg { 1.0 } else { 0.0 },
            ),
            (ScreenLayout::MergedFocus, Shown::Bottom) => (0.96, 0.0),
            _ => (1.0, 0.0),
        }
    }
}

/// the top screen's width at the console's res, its own shape
/// a wider one shows a game that a widescreen code makes draw a wider scene into the same 400x240
pub const TOP_WIDTH: f32 = 400.0;

/// the bottom screen's size next to the big top one, half the console's
const LARGE_TOP_BOTTOM: (u32, u32) = (160, 120);

/// figures out where the screens go in a window, keeping the 3DS's aspect ratio (or the top screen top_w wide),
/// rotating and centering them, scaled by a whole number when integer asks and the window has room
/// a screen that doesn't show has no place
pub fn layout(window_width: u32, window_height: u32, arrangement: ScreenLayout, orientation: ScreenOrientation, top_w: f32, integer: bool) -> (Option<Viewport>, Option<Viewport>) {
    let (layout_width, layout_height) = arrangement.size_f(top_w);
    let (total_width, total_height) = if matches!(orientation, ScreenOrientation::East | ScreenOrientation::West) {
        (layout_height, layout_width)
    } else {
        (layout_width, layout_height)
    };

    let mut scale = (window_width as f32 / total_width).min(window_height as f32 / total_height);
    if integer && scale >= 1.0 {
        scale = scale.floor();
    }

    let top = (arrangement != ScreenLayout::BottomOnly).then_some(Viewport {
        x: 0.0,
        y: 0.0,
        width: top_w * scale,
        height: 240.0 * scale,
    });
    let bottom = match arrangement {
        // the bottom screen is narrower, so it's centered under the top one
        ScreenLayout::Stacked => Some(Viewport {
            x: (layout_width - 320.0) / 2.0 * scale,
            y: 240.0 * scale,
            width: 320.0 * scale,
            height: 240.0 * scale,
        }),
        ScreenLayout::SideBySide => Some(Viewport {
            x: top_w * scale,
            y: 0.0,
            width: 320.0 * scale,
            height: 240.0 * scale,
        }),
        ScreenLayout::LargeTop => {
            // half the top screen's scale, a whole number of it when the
            // screens are scaled by whole numbers
            let half = (LARGE_TOP_BOTTOM.0 as f32 / 320.0) * scale;
            let small = if integer && half >= 1.0 { half.floor() } else { half };
            Some(Viewport {
                x: top_w * scale,
                y: 240.0 * scale - 240.0 * small,
                width: 320.0 * small,
                height: 240.0 * small,
            })
        }
        ScreenLayout::TopOnly => None,
        ScreenLayout::BottomOnly => Some(Viewport {
            x: 0.0,
            y: 0.0,
            width: 320.0 * scale,
            height: 240.0 * scale,
        }),
        ScreenLayout::MergedHud => {
            // Default single-region fallback for legacy callers (top-right, 25% width)
            let hud_w = top_w * 0.25 * scale;
            let hud_h = hud_w * (240.0 / 320.0);
            let margin = 4.0 * scale;
            Some(Viewport {
                x: (top_w * scale - hud_w - margin).max(0.0),
                y: margin,
                width: hud_w,
                height: hud_h,
            })
        }
        ScreenLayout::MergedFocus => {
            // Fused PC Menu Focus: bottom screen expanded & centered over the live top screen (4:3)
            let focus_h = 240.0 * 0.88 * scale;
            let focus_w = (focus_h * (320.0 / 240.0)).min(top_w * 0.94 * scale);
            let final_h = focus_w * (240.0 / 320.0);
            Some(Viewport {
                x: (top_w * scale - focus_w) * 0.5,
                y: (240.0 * scale - final_h) * 0.5,
                width: focus_w,
                height: final_h,
            })
        }
    };

    let canvas_width = layout_width * scale;
    let canvas_height = layout_height * scale;
    let rotate = |viewport: Viewport| {
        let Viewport { x, y, width, height } = viewport;
        let (x, y, width, height) = match orientation {
            ScreenOrientation::North => (x, y, width, height),
            ScreenOrientation::East => (canvas_height - y - height, x, height, width),
            ScreenOrientation::South => (canvas_width - x - width, canvas_height - y - height, width, height),
            ScreenOrientation::West => (y, canvas_width - x - width, height, width),
        };
        Viewport { x, y, width, height }
    };
    let (top, bottom) = (top.map(rotate), bottom.map(rotate));

    let mut offset_x = (window_width as f32 - total_width * scale) / 2.0;
    let mut offset_y = (window_height as f32 - total_height * scale) / 2.0;
    if integer {
        // whole pixels, or every texel wouldn't get the same size
        offset_x = offset_x.floor();
        offset_y = offset_y.floor();
    }
    let offset = |viewport: Viewport| Viewport {
        x: offset_x + viewport.x,
        y: offset_y + viewport.y,
        ..viewport
    };
    (top.map(offset), bottom.map(offset))
}

/// computes all placed bottom-screen widgets (viewport + normalized UV sub-rectangle)
/// used by both presenters and mouse touchscreen hit-testing for smart 1-screen HUD fusion
pub fn bottom_regions(
    window_width: u32,
    window_height: u32,
    arrangement: ScreenLayout,
    orientation: ScreenOrientation,
    top_w: f32,
    integer: bool,
    hud: HudSettings,
) -> Vec<BottomRegion> {
    bottom_regions_for_mode(window_width, window_height, arrangement, orientation, top_w, integer, hud, BottomMode::Other)
}

/// Computes the exact active bottom-screen viewport(s) & UV crop(s) for a given `BottomMode`.
/// Used identically by VulkanPresenter, GlPresenter, touch hit-testing, and egui custom HUD frames
/// so GPU textures and decorative PC frames align to the exact pixel!
pub fn bottom_regions_for_mode(
    window_width: u32,
    window_height: u32,
    arrangement: ScreenLayout,
    orientation: ScreenOrientation,
    top_w: f32,
    integer: bool,
    hud: HudSettings,
    mode: BottomMode,
) -> Vec<BottomRegion> {
    if arrangement != ScreenLayout::MergedHud {
        let (_, bottom) = layout(window_width, window_height, arrangement, orientation, top_w, integer);
        return bottom
            .map(|viewport| BottomRegion {
                viewport,
                uv: [0.0, 0.0, 1.0, 1.0],
                key_mode: 0.0,
            })
            .into_iter()
            .collect();
    }

    let (top, _) = layout(window_width, window_height, ScreenLayout::TopOnly, orientation, top_w, integer);
    let Some(top) = top else {
        return Vec::new();
    };

    let frac = hud.scale.clamp(0.18, 0.55);
    let margin = (top.height * 0.018).max(6.0);
    let default_key = if hud.hide_blue_bg { 1.0 } else { 0.0 };
    let place_in_corner = |w: f32, h: f32, corner: HudCorner| -> Viewport {
        let (x, y) = match corner {
            // Sits cleanly below top zone-name banner (14%) and above bottom HP/MP & dialogue boxes
            HudCorner::MiddleRight => {
                let top_safe = top.y + top.height * 0.145;
                let max_y = (top.y + top.height - h - margin).max(top.y + margin);
                (top.x + top.width - w - margin, top_safe.min(max_y))
            }
            HudCorner::TopRight => (top.x + top.width - w - margin, top.y + margin),
            HudCorner::TopLeft => (top.x + margin, top.y + margin),
            HudCorner::BottomRight => (top.x + top.width - w - margin, top.y + top.height - h - margin),
            HudCorner::BottomLeft => (top.x + margin, top.y + top.height - h - margin),
            HudCorner::Custom => {
                let avail_x = (top.width - w - margin * 2.0).max(0.0);
                let avail_y = (top.height - h - margin * 2.0).max(0.0);
                (
                    top.x + margin + avail_x * hud.custom_x.clamp(0.0, 1.0),
                    top.y + margin + avail_y * hud.custom_y.clamp(0.0, 1.0),
                )
            }
        };
        Viewport { x, y, width: w, height: h }
    };

    match hud.crop {
        HudCrop::CustomPc => {
            // Engine-driven PC HUD: each Camp scene gets its own tightly-cropped, purpose-built PC layout
            match mode {
                BottomMode::Empty => Vec::new(),
                BottomMode::Exploration => {
                    if !hud.show_minimap {
                        return Vec::new();
                    }
                    // Sleek 21% Area Map mini-radar tucked under the zone-name banner
                    let radar_w = top.width * 0.21;
                    let radar_h = radar_w * ((240.0 * 0.78) / (320.0 * 0.80));
                    vec![BottomRegion {
                        viewport: Viewport {
                            x: top.x + top.width - radar_w - margin,
                            y: top.y + (top.height * 0.145).max(26.0),
                            width: radar_w,
                            height: radar_h,
                        },
                        uv: [0.17, 0.18, 0.80, 0.78],
                        key_mode: 2.0, // Clean cyber-cyan radar frame
                    }]
                }
                BottomMode::ExplorationDigitter => {
                    // Readable 28% Digitter feed on top-right with crisp scrollable message list
                    let w = top.width * 0.28;
                    let h = w * ((240.0 * 0.86) / (320.0 * 0.83));
                    vec![BottomRegion {
                        viewport: Viewport {
                            x: top.x + top.width - w - margin,
                            y: top.y + (top.height * 0.145).max(26.0),
                            width: w,
                            height: h,
                        },
                        uv: [0.16, 0.12, 0.83, 0.86],
                        key_mode: 5.0, // Crisp framed panel
                    }]
                }
                BottomMode::Combat => {
                    // Tightly crop out the useless "CAMERA L / R CAMERA" top strip -> place cleanly bottom-right
                    // opposite the HP/MP/SP gauge at bottom-left, leaving 100% of the 3D battle arena clear!
                    let w = top.width * frac.clamp(0.32, 0.45);
                    let h = w * ((240.0 * 0.79) / (320.0 * 0.97));
                    let footer_pad = (top.height * 0.036).max(20.0);
                    vec![BottomRegion {
                        viewport: Viewport {
                            x: top.x + top.width - w - margin,
                            y: (top.y + top.height - h - footer_pad).max(top.y + margin),
                            width: w,
                            height: h,
                        },
                        uv: [0.015, 0.17, 0.97, 0.79],
                        key_mode: 4.0, // Clean Battle Orders panel
                    }]
                }
                BottomMode::Items => {
                    // Strip ALL empty blue 3DS wallpaper top/bottom/sides -> ONLY the dark 2x5 ITEM LIST grid!
                    let w = top.width * frac.clamp(0.32, 0.45);
                    let h = w * ((240.0 * 0.66) / (320.0 * 0.93));
                    let top_pad = (top.height * 0.18).max(32.0);
                    vec![BottomRegion {
                        viewport: Viewport {
                            x: top.x + top.width - w - margin,
                            y: top.y + top_pad,
                            width: w,
                            height: h,
                        },
                        uv: [0.035, 0.16, 0.93, 0.66],
                        key_mode: 5.0, // Clean Inventory panel
                    }]
                }
                BottomMode::Digivice => {
                    // Position cleanly top-right above Agumon's head & LIFE hearts, stripping redundant bottom bar
                    let w = top.width * frac.clamp(0.32, 0.42);
                    let h = w * ((240.0 * 0.90) / (320.0 * 0.97));
                    let top_pad = (top.height * 0.055).max(28.0);
                    vec![BottomRegion {
                        viewport: Viewport {
                            x: top.x + top.width - w - margin,
                            y: top.y + top_pad,
                            width: w,
                            height: h,
                        },
                        uv: [0.015, 0.01, 0.97, 0.90],
                        key_mode: 5.0, // Clean Digivice Menu panel
                    }]
                }
                BottomMode::CenterMenu => {
                    // Large centered PC menu for System, Settings, Save/Load, Shops (where top screen is only blue gears!)
                    let max_h = (top.height * 0.76).max(120.0);
                    let aspect = (320.0 * 0.98) / (240.0 * 0.91);
                    let w = (top.width * 0.56).min(max_h * aspect);
                    let h = w / aspect;
                    vec![BottomRegion {
                        viewport: Viewport {
                            x: top.x + (top.width - w) * 0.5,
                            y: top.y + (top.height - h) * 0.5,
                            width: w,
                            height: h,
                        },
                        uv: [0.01, 0.01, 0.98, 0.91],
                        key_mode: 5.0, // Crisp solid centered PC menu
                    }]
                }
                BottomMode::Other => {
                    // Safe fallback for choices, questions, gym, clinic, minigames
                    let panel_w = top.width * frac;
                    let panel_h = panel_w * (240.0 / 320.0);
                    vec![BottomRegion {
                        viewport: place_in_corner(panel_w, panel_h, hud.corner),
                        uv: [0.0, 0.0, 1.0, 1.0],
                        key_mode: 5.0,
                    }]
                }
            }
        }
        HudCrop::SmartFull => {
            let w = top.width * frac;
            let h = w * (240.0 / 320.0);
            vec![BottomRegion {
                viewport: place_in_corner(w, h, hud.corner),
                uv: [0.0, 0.0, 1.0, 1.0],
                key_mode: default_key,
            }]
        }
        HudCrop::MinimapOnly => {
            let w = top.width * frac;
            let h = w * (240.0 / (320.0 * 0.81));
            vec![BottomRegion {
                viewport: place_in_corner(w, h, hud.corner),
                uv: [0.19, 0.0, 0.81, 1.0],
                key_mode: default_key,
            }]
        }
        HudCrop::OrdersBar => {
            let col_h = top.height * (frac * 1.45).clamp(0.32, 0.62);
            let col_w = col_h * ((320.0 * 0.20) / (240.0 * 0.90));
            let vp = Viewport {
                x: top.x + margin,
                y: top.y + (top.height - col_h) * 0.36,
                width: col_w,
                height: col_h,
            };
            vec![BottomRegion {
                viewport: vp,
                uv: [0.0, 0.08, 0.20, 0.90],
                key_mode: default_key,
            }]
        }
        HudCrop::WidgetsSplit => {
            let map_w = top.width * frac;
            let map_h = map_w * (240.0 / (320.0 * 0.81));
            let map_vp = place_in_corner(map_w, map_h, hud.corner);

            let col_h = top.height * (frac * 1.38).clamp(0.30, 0.56);
            let col_w = col_h * ((320.0 * 0.20) / (240.0 * 0.90));
            let col_vp = Viewport {
                x: top.x + margin,
                y: top.y + top.height * 0.13,
                width: col_w,
                height: col_h,
            };

            vec![
                BottomRegion { viewport: map_vp, uv: [0.19, 0.0, 0.81, 1.0], key_mode: default_key },
                BottomRegion { viewport: col_vp, uv: [0.0, 0.08, 0.20, 0.90], key_mode: default_key },
            ]
        }
    }
}

/// how the top screen's two pictures (one per eye) get shown when the title draws in 3D
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StereoMode {
    /// the left eye's picture alone, like w/ the 3D slider down
    #[default]
    Off,
    /// the eyes mixed into red for the left one and cyan for the right, for
    /// glasses of those colors
    Anaglyph,
    /// each eye in its half of the window, for 3D TVs and headsets
    SideBySide,
    /// the same squeezed to half width, a 3D TV stretches it back
    HalfSideBySide,
    /// the eyes on alternate rows of the window, for passive 3D monitors
    Interlaced,
}

/// the 3D a presenter shows
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Stereo {
    pub mode: StereoMode,
    /// the right eye's picture where the left one's goes, for cross eyed viewing, glasses worn backwards or rows counted the other way
    pub swap: bool,
}

/// which picture a place in the window shows
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// the top screen, as the left eye sees it
    Top,
    /// the top screen as the right eye sees it
    Right,
    Bottom,
    /// the top screen's two pictures mixed like the stereo mode does
    Both,
}

/// the screens a frame draws, where and from which picture
/// the 3D shows when the title drew a picture for the right eye,
/// side by side shows the left one's twice otherwise so a 3D TV keeps its halves
pub fn place(window_width: u32, window_height: u32, arrangement: ScreenLayout, orientation: ScreenOrientation, top_width: f32, integer: bool, stereo: Stereo, right: bool) -> Vec<(Viewport, Shown)> {
    let screens = |(top, bottom): (Option<Viewport>, Option<Viewport>), eye: Shown| {
        top.map(|viewport| (viewport, eye)).into_iter().chain(bottom.map(|viewport| (viewport, Shown::Bottom)))
    };
    let (first, second) = match (right, stereo.swap) {
        (false, _) => (Shown::Top, Shown::Top),
        (true, false) => (Shown::Top, Shown::Right),
        (true, true) => (Shown::Right, Shown::Top),
    };
    match stereo.mode {
        StereoMode::Off => screens(layout(window_width, window_height, arrangement, orientation, top_width, integer), Shown::Top).collect(),
        StereoMode::Anaglyph | StereoMode::Interlaced => {
            let top = if right { Shown::Both } else { Shown::Top };
            screens(layout(window_width, window_height, arrangement, orientation, top_width, integer), top).collect()
        }
        StereoMode::SideBySide => {
            // each half a window of its own
            let half = window_width / 2;
            let places = layout(half, window_height, arrangement, orientation, top_width, integer);
            let moved = |(viewport, shown): (Viewport, Shown)| (Viewport { x: viewport.x + half as f32, ..viewport }, shown);
            screens(places, first).chain(screens(places, second).map(moved)).collect()
        }
        StereoMode::HalfSideBySide => {
            // the whole window's places, squeezed into each half
            let places = layout(window_width, window_height, arrangement, orientation, top_width, integer);
            let half = window_width as f32 / 2.0;
            let squeezed = |by: f32| move |(viewport, shown): (Viewport, Shown)| {
                (Viewport { x: viewport.x / 2.0 + by, width: viewport.width / 2.0, ..viewport }, shown)
            };
            screens(places, first).map(squeezed(0.0)).chain(screens(places, second).map(squeezed(half))).collect()
        }
    }
}

/// like `place`, plus UV crop rectangles `[u0, v0, u_w, v_h]` and optional per-region shader key_mode
pub fn place_with_hud(
    window_width: u32,
    window_height: u32,
    arrangement: ScreenLayout,
    orientation: ScreenOrientation,
    top_width: f32,
    integer: bool,
    stereo: Stereo,
    right: bool,
    hud: HudSettings,
) -> Vec<(Viewport, Shown, [f32; 4], Option<f32>)> {
    place_with_hud_mode(window_width, window_height, arrangement, orientation, top_width, integer, stereo, right, hud, BottomMode::Other)
}

/// like `place_with_hud`, driven by the smoothed `BottomMode` from the 64x48 bottom-screen probe
pub fn place_with_hud_mode(
    window_width: u32,
    window_height: u32,
    arrangement: ScreenLayout,
    orientation: ScreenOrientation,
    top_width: f32,
    integer: bool,
    stereo: Stereo,
    right: bool,
    hud: HudSettings,
    mode: BottomMode,
) -> Vec<(Viewport, Shown, [f32; 4], Option<f32>)> {
    let full = [0.0, 0.0, 1.0, 1.0];
    if arrangement == ScreenLayout::MergedHud && matches!(stereo.mode, StereoMode::Off | StereoMode::Anaglyph | StereoMode::Interlaced) {
        let (top, _) = layout(window_width, window_height, ScreenLayout::TopOnly, orientation, top_width, integer);
        let eye = match stereo.mode {
            StereoMode::Off => Shown::Top,
            _ => if right { Shown::Both } else { Shown::Top },
        };
        let mut out = Vec::new();
        if let Some(vp) = top {
            out.push((vp, eye, full, None));
        }
        for region in bottom_regions_for_mode(window_width, window_height, arrangement, orientation, top_width, integer, hud, mode) {
            out.push((region.viewport, Shown::Bottom, region.uv, Some(region.key_mode)));
        }
        return out;
    }
    place(window_width, window_height, arrangement, orientation, top_width, integer, stereo, right)
        .into_iter()
        .map(|(vp, shown)| (vp, shown, full, None))
        .collect()
}

#[derive(Debug, thiserror::Error)]
pub enum PresentError {
    #[error("{0}")]
    Backend(String),
    #[error("the swapchain is out of date and was recreated")]
    OutOfDate,
}

pub trait Presenter {
    fn name(&self) -> &'static str;

    /// draws both screens into the window, and the overlay over them
    /// right is the top screen's picture for the right eye, empty when the title draws no 3D or none is shown
    fn present(
        &mut self,
        top: ScreenImage<'_>,
        bottom: ScreenImage<'_>,
        right: ScreenImage<'_>,
        overlay: &Overlay,
    ) -> Result<(), PresentError>;

    /// the window changed size
    fn resize(&mut self, width: u32, height: u32);

    /// how the screens are arranged from the next frame on
    fn set_layout(&mut self, arrangement: ScreenLayout);

    /// sets the orientation of both screens
    fn set_orientation(&mut self, orientation: ScreenOrientation);

    /// how wide the top screen shows, TOP_WIDTH for the console's shape
    fn set_top_width(&mut self, width: f32);

    /// how the screens are filtered, and if they're scaled by whole numbers, from the next frame on
    fn set_scaling(&mut self, filter: ScreenFilter, integer: bool);

    /// how the 3D shows from the next frame on
    fn set_stereo(&mut self, stereo: Stereo);

    /// live single-screen HUD fusion settings (position, crop widgets, scale, opacity, blue-bg keying)
    fn set_hud(&mut self, hud: HudSettings);

    /// Sets the exact game bottom-screen context mode (driven from 3DS RAM CampObjectManager with 0 GPU overhead)
    fn set_bottom_mode(&mut self, _mode: BottomMode) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(viewport: Viewport) -> (f32, f32, f32, f32) {
        (viewport.x, viewport.y, viewport.width, viewport.height)
    }

    #[test]
    fn layout_keeps_the_aspect_ratio_and_centers() {
        // a window exactly 400x480 needs no scaling or offset
        let (top, bottom) = layout(400, 480, ScreenLayout::Stacked, ScreenOrientation::North, TOP_WIDTH, false);
        let (top, bottom) = (top.unwrap(), bottom.unwrap());
        assert_eq!(top.x, 0.0);
        assert_eq!(top.y, 0.0);
        assert_eq!(top.width, 400.0);
        assert_eq!(bottom.y, 240.0);
        assert_eq!(bottom.x, 40.0);
        assert_eq!(bottom.width, 320.0);

        // doubling both dimensions doubles the scale
        let top = layout(800, 960, ScreenLayout::Stacked, ScreenOrientation::North, TOP_WIDTH, false).0.unwrap();
        assert_eq!(top.width, 800.0);
        assert_eq!(top.height, 480.0);

        // a window that's too wide letterboxes horizontally
        let top = layout(1000, 480, ScreenLayout::Stacked, ScreenOrientation::North, TOP_WIDTH, false).0.unwrap();
        assert_eq!(top.width, 400.0);
        assert_eq!(top.x, 300.0);
    }

    #[test]
    fn the_other_layouts_place_the_screens_their_way() {
        // side by side, the bottom screen starts where the top one ends
        let (top, bottom) = layout(1440, 480, ScreenLayout::SideBySide, ScreenOrientation::North, TOP_WIDTH, false);
        let (top, bottom) = (top.unwrap(), bottom.unwrap());
        assert_eq!((top.x, top.y, top.width), (0.0, 0.0, 800.0));
        assert_eq!((bottom.x, bottom.y, bottom.width, bottom.height), (800.0, 0.0, 640.0, 480.0));

        // the top screen alone fills a window of its shape, and a taller
        // one centers it
        let (top, bottom) = layout(800, 960, ScreenLayout::TopOnly, ScreenOrientation::North, TOP_WIDTH, false);
        assert!(bottom.is_none());
        let top = top.unwrap();
        assert_eq!((top.x, top.y, top.width, top.height), (0.0, 240.0, 800.0, 480.0));

        // and so does the bottom screen alone, a wider window centering it
        let (top, bottom) = layout(800, 480, ScreenLayout::BottomOnly, ScreenOrientation::North, TOP_WIDTH, false);
        assert!(top.is_none());
        let bottom = bottom.unwrap();
        assert_eq!((bottom.x, bottom.y, bottom.width, bottom.height), (80.0, 0.0, 640.0, 480.0));
    }

    #[test]
    fn all_layouts_center_the_visible_screens() {
        for (arrangement, expected) in [
            (ScreenLayout::Stacked, (Some((100.0, 20.0, 800.0, 480.0)), Some((180.0, 500.0, 640.0, 480.0)))),
            (ScreenLayout::SideBySide, (Some((140.0, 380.0, 400.0, 240.0)), Some((540.0, 380.0, 320.0, 240.0)))),
            (ScreenLayout::LargeTop, (Some((220.0, 380.0, 400.0, 240.0)), Some((620.0, 500.0, 160.0, 120.0)))),
            (ScreenLayout::TopOnly, (Some((100.0, 260.0, 800.0, 480.0)), None)),
            (ScreenLayout::BottomOnly, (None, Some((20.0, 140.0, 960.0, 720.0)))),
        ] {
            let (top, bottom) = layout(1000, 1000, arrangement, ScreenOrientation::North, TOP_WIDTH, true);
            assert_eq!((top.map(bounds), bottom.map(bounds)), expected, "{arrangement:?}");
        }
    }

    #[test]
    fn the_large_top_screen_takes_most_of_the_window() {
        // the bottom screen at half size sits at the top one's lower right
        let (top, bottom) = layout(1120, 480, ScreenLayout::LargeTop, ScreenOrientation::North, TOP_WIDTH, false);
        let (top, bottom) = (top.unwrap(), bottom.unwrap());
        assert_eq!((top.x, top.y, top.width, top.height), (0.0, 0.0, 800.0, 480.0));
        assert_eq!((bottom.x, bottom.y, bottom.width, bottom.height), (800.0, 240.0, 320.0, 240.0));
    }

    /// a wider top screen fills a window of its shape, and the screens
    /// around it move over to make room
    #[test]
    fn a_wider_top_screen_takes_its_shape() {
        let wide = 240.0 * 16.0 / 9.0;
        let (top, _) = layout(1920, 1080, ScreenLayout::TopOnly, ScreenOrientation::North, wide, false);
        let top = top.unwrap();
        assert_eq!((top.x, top.y, top.width.round(), top.height), (0.0, 0.0, 1920.0, 1080.0));

        // stacked, the bottom screen stays centered under it
        let (top, bottom) = layout(560, 480, ScreenLayout::Stacked, ScreenOrientation::North, 560.0, false);
        let (top, bottom) = (top.unwrap(), bottom.unwrap());
        assert_eq!((top.x, top.width), (0.0, 560.0));
        assert_eq!((bottom.x, bottom.width), (120.0, 320.0));

        // side by side, it starts where the top screen ends
        let (_, bottom) = layout(880, 240, ScreenLayout::SideBySide, ScreenOrientation::North, 560.0, false);
        assert_eq!(bottom.unwrap().x, 560.0);
        assert_eq!(ScreenLayout::TopOnly.size(wide), (427, 240));
    }

    /// the screens each stereo mode draws, from which picture and where
    #[test]
    fn the_stereo_modes_place_the_eyes() {
        let on = |mode| Stereo { mode, swap: false };
        let shown = |places: &[(Viewport, Shown)]| places.iter().map(|(_, shown)| *shown).collect::<Vec<_>>();
        let at = |places: &[(Viewport, Shown)], index: usize| {
            let viewport = places[index].0;
            (viewport.x, viewport.y, viewport.width, viewport.height)
        };

        // off, or a title drawing no 3D, the screens as ever
        let off = place(400, 480, ScreenLayout::Stacked, ScreenOrientation::North, TOP_WIDTH, false, on(StereoMode::Off), true);
        assert_eq!(shown(&off), [Shown::Top, Shown::Bottom]);
        let flat = place(400, 480, ScreenLayout::Stacked, ScreenOrientation::North, TOP_WIDTH, false, on(StereoMode::Anaglyph), false);
        assert_eq!(shown(&flat), [Shown::Top, Shown::Bottom]);

        // red and cyan or rows, both pictures where the top screen goes
        let mixed = place(400, 480, ScreenLayout::Stacked, ScreenOrientation::North, TOP_WIDTH, false, on(StereoMode::Interlaced), true);
        assert_eq!(shown(&mixed), [Shown::Both, Shown::Bottom]);
        assert_eq!(at(&mixed, 0), (0.0, 0.0, 400.0, 240.0));

        // side by side, each half a window of its own
        let halves = place(800, 480, ScreenLayout::Stacked, ScreenOrientation::North, TOP_WIDTH, false, on(StereoMode::SideBySide), true);
        assert_eq!(shown(&halves), [Shown::Top, Shown::Bottom, Shown::Right, Shown::Bottom]);
        assert_eq!(at(&halves, 0), (0.0, 0.0, 400.0, 240.0));
        assert_eq!(at(&halves, 2), (400.0, 0.0, 400.0, 240.0));
        assert_eq!(at(&halves, 3), (440.0, 240.0, 320.0, 240.0));

        // squeezed, the whole window's places at half width in each half
        let squeezed = place(800, 480, ScreenLayout::Stacked, ScreenOrientation::North, TOP_WIDTH, false, on(StereoMode::HalfSideBySide), true);
        assert_eq!(shown(&squeezed), [Shown::Top, Shown::Bottom, Shown::Right, Shown::Bottom]);
        assert_eq!(at(&squeezed, 0), (100.0, 0.0, 200.0, 240.0));
        assert_eq!(at(&squeezed, 1), (120.0, 240.0, 160.0, 240.0));
        assert_eq!(at(&squeezed, 2), (500.0, 0.0, 200.0, 240.0));

        // swapped, the right eye on the left, and w/ no 3D drawn both halves are the left eye's
        let swapped = place(800, 480, ScreenLayout::Stacked, ScreenOrientation::North, TOP_WIDTH, false, Stereo { mode: StereoMode::SideBySide, swap: true }, true);
        assert_eq!(shown(&swapped), [Shown::Right, Shown::Bottom, Shown::Top, Shown::Bottom]);
        let flat = place(800, 480, ScreenLayout::TopOnly, ScreenOrientation::North, TOP_WIDTH, false, on(StereoMode::SideBySide), false);
        assert_eq!(shown(&flat), [Shown::Top, Shown::Top]);
    }

    #[test]
    fn the_screens_rotate_together() {
        use ScreenOrientation::{East, South, West};

        for (orientation, width, height, expected) in [
            (East, 240, 560, ((0.0, 0.0, 240.0, 400.0), (0.0, 400.0, 120.0, 160.0))),
            (South, 560, 240, ((160.0, 0.0, 400.0, 240.0), (0.0, 0.0, 160.0, 120.0))),
            (West, 240, 560, ((0.0, 160.0, 240.0, 400.0), (120.0, 0.0, 120.0, 160.0))),
        ] {
            let (top, bottom) = layout(width, height, ScreenLayout::LargeTop, orientation, TOP_WIDTH, false);
            assert_eq!((bounds(top.unwrap()), bounds(bottom.unwrap())), expected, "{orientation:?}");
        }
    }

    #[test]
    fn rotated_layouts_keep_integer_scaling() {
        let (top, bottom) = layout(1001, 1201, ScreenLayout::Stacked, ScreenOrientation::East, 560.0, true);
        assert_eq!(bounds(top.unwrap()), (500.0, 40.0, 480.0, 1120.0));
        assert_eq!(bounds(bottom.unwrap()), (20.0, 280.0, 480.0, 640.0));
    }

    #[test]
    fn stereo_places_rotate_within_each_eye() {
        for (mode, width, expected) in [
            (StereoMode::SideBySide, 960, [
                (240.0, 0.0, 240.0, 400.0), (0.0, 40.0, 240.0, 320.0),
                (720.0, 0.0, 240.0, 400.0), (480.0, 40.0, 240.0, 320.0),
            ]),
            (StereoMode::HalfSideBySide, 480, [
                (120.0, 0.0, 120.0, 400.0), (0.0, 40.0, 120.0, 320.0),
                (360.0, 0.0, 120.0, 400.0), (240.0, 40.0, 120.0, 320.0),
            ]),
        ] {
            let places = place(width, 400, ScreenLayout::Stacked, ScreenOrientation::East,
                TOP_WIDTH, false, Stereo { mode, swap: false }, true);
            let actual: Vec<_> = places.iter().map(|(viewport, _)| bounds(*viewport)).collect();
            assert_eq!(actual, expected, "{mode:?}");
        }
    }

    #[test]
    fn integer_scaling_keeps_whole_multiples() {
        // 2.5 times fits, 2 is used and the rest is border
        let top = layout(1000, 1200, ScreenLayout::Stacked, ScreenOrientation::North, TOP_WIDTH, true).0.unwrap();
        assert_eq!((top.width, top.height), (800.0, 480.0));
        assert_eq!((top.x, top.y), (100.0, 120.0));
        // a window smaller than the console's screens still shows them whole
        let top = layout(200, 240, ScreenLayout::Stacked, ScreenOrientation::North, TOP_WIDTH, true).0.unwrap();
        assert_eq!(top.width, 200.0);
        // an odd window puts the screens on whole pixels
        let (top, bottom) = layout(1001, 961, ScreenLayout::Stacked, ScreenOrientation::North, TOP_WIDTH, true);
        assert_eq!((top.unwrap().x, top.unwrap().y), (100.0, 0.0));
        assert_eq!(bottom.unwrap().x, 180.0);
        // the small bottom screen of the big top layout keeps a whole scale
        let (top, bottom) = layout(1680, 720, ScreenLayout::LargeTop, ScreenOrientation::North, TOP_WIDTH, true);
        assert_eq!(top.unwrap().width, 1200.0);
        assert_eq!((bottom.unwrap().width, bottom.unwrap().height), (320.0, 240.0));
    }

    #[test]
    fn merged_single_screen_layouts_fuse_bottom_inside_top() {
        let hud = HudSettings::default();
        for mode in [ScreenLayout::MergedHud, ScreenLayout::MergedFocus] {
            assert_eq!(mode.size(TOP_WIDTH), (400, 240));
            let (top, bottom) = layout(800, 480, mode, ScreenOrientation::North, TOP_WIDTH, false);
            let top = top.expect("top screen present");
            let bottom = bottom.expect("fused bottom overlay present");
            assert_eq!((top.x, top.y, top.width, top.height), (0.0, 0.0, 800.0, 480.0));
            assert!(bottom.x >= top.x && bottom.y >= top.y);
            assert!(bottom.x + bottom.width <= top.x + top.width + 0.01);
            assert!(bottom.y + bottom.height <= top.y + top.height + 0.01);
            let ratio = bottom.width / bottom.height;
            assert!((ratio - (4.0 / 3.0)).abs() < 0.01, "4:3 aspect preserved: {ratio}");
        }
        // CustomPc produces purpose-built context-driven regions per BottomMode
        let wide = 240.0 * 16.0 / 9.0;
        assert!(bottom_regions_for_mode(1280, 720, ScreenLayout::MergedHud, ScreenOrientation::North, wide, false, hud, BottomMode::Empty).is_empty());
        let exp_regions = bottom_regions_for_mode(1280, 720, ScreenLayout::MergedHud, ScreenOrientation::North, wide, false, hud, BottomMode::Exploration);
        assert_eq!(exp_regions.len(), 1);
        assert_eq!(exp_regions[0].key_mode, 2.0);
        let no_radar = HudSettings { show_minimap: false, ..hud };
        assert!(bottom_regions_for_mode(1280, 720, ScreenLayout::MergedHud, ScreenOrientation::North, wide, false, no_radar, BottomMode::Exploration).is_empty());
        let combat_regions = bottom_regions_for_mode(1280, 720, ScreenLayout::MergedHud, ScreenOrientation::North, wide, false, hud, BottomMode::Combat);
        assert_eq!(combat_regions.len(), 1);
        assert_eq!(combat_regions[0].key_mode, 4.0);
        let items_regions = bottom_regions_for_mode(1280, 720, ScreenLayout::MergedHud, ScreenOrientation::North, wide, false, hud, BottomMode::Items);
        assert_eq!(items_regions.len(), 1);
        assert_eq!(items_regions[0].key_mode, 5.0);
        let digi_regions = bottom_regions_for_mode(1280, 720, ScreenLayout::MergedHud, ScreenOrientation::North, wide, false, hud, BottomMode::Digivice);
        assert_eq!(digi_regions.len(), 1);
        assert_eq!(digi_regions[0].key_mode, 5.0);
        let digitter_regions = bottom_regions_for_mode(1280, 720, ScreenLayout::MergedHud, ScreenOrientation::North, wide, false, hud, BottomMode::ExplorationDigitter);
        assert_eq!(digitter_regions.len(), 1);
        let center_regions = bottom_regions_for_mode(1280, 720, ScreenLayout::MergedHud, ScreenOrientation::North, wide, false, hud, BottomMode::CenterMenu);
        assert_eq!(center_regions.len(), 1);
        assert!(center_regions[0].viewport.width > digi_regions[0].viewport.width);

        // WidgetsSplit produces 2 independent widgets (minimap/status + orders/Digivice bar)
        let split_hud = HudSettings { crop: HudCrop::WidgetsSplit, ..hud };
        let widgets = bottom_regions(1280, 720, ScreenLayout::MergedHud, ScreenOrientation::North, wide, false, split_hud);
        assert_eq!(widgets.len(), 2);
        assert_eq!(ScreenLayout::MergedHud.blend_params(Shown::Top, hud), (1.0, 0.0));
        assert_eq!(ScreenLayout::MergedHud.blend_params(Shown::Bottom, hud), (0.92, 1.0));
        assert_eq!(ScreenLayout::MergedFocus.blend_params(Shown::Bottom, hud), (0.96, 0.0));
    }
}
