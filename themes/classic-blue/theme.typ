#import "/.cac/base.typ" as base

// The style values (fonts, sizes, the blue accent, page) are in
// theme.toml, where a CV's own settings can change them. This file keeps
// the classic layout: a centered header and ruled section headings.
#let theme = base.extend(components: base.classic_components())
