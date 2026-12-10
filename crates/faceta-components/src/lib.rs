//! An optional component library for Faceta.
//!
//! Faceta itself ships no widget catalog: an application composes controls
//! from nodes, layout, style, and semantics. This crate is one such
//! composition, kept separate so an application can take it, replace it, or
//! ignore it. Everything here is stateless: a component projects the state the
//! application owns and returns nodes with their own semantic roles.
//!
//! ```
//! use faceta_components::action::Button;
//! use faceta_core::identity::NodeKey;
//! use faceta_style::Theme;
//!
//! let button = Button::new(NodeKey::from_static("save"), "Save", ())
//!     .view(&Theme::dark());
//! assert_eq!(button.child_count(), 0);
//! ```

pub mod action;
pub mod dialog;
pub mod display;
pub mod feedback;
pub mod field;
pub mod list;
pub mod menu;
pub mod navigation;
pub mod theme;

pub use action::{Button, IconButton, Variant};
pub use dialog::{Dialog, Width as DialogWidth, confirm};
pub use display::{Avatar, Badge, ProgressRing, Separator};
pub use feedback::{Banner, EmptyState, Skeleton, Toast, Tone};
pub use field::{TextInput, apply, field};
pub use list::{List, ListItem, Tab, Tabs};
pub use menu::{Menu, MenuButton, MenuItem};
pub use navigation::{Breadcrumb, Crumb, Toolbar};
pub use theme::{NAMESPACE, role};

/// The semantic role namespace every component in this library uses.
pub const ROLE_NAMESPACE: &str = NAMESPACE;
