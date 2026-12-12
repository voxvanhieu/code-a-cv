#import "/.cac/base.typ" as base

// The style values (fonts, sizes, page) are in theme.toml, where a CV's
// own settings can change them. This file keeps the classic layout with a
// rule under the header.
#let theme = base.extend(components: base.classic_components(header_rule: true))
