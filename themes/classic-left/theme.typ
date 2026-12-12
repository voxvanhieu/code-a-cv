#import "/.cac/base.typ" as base

// The style values (fonts, sizes, page) are in theme.toml, where a CV's
// own settings can change them. This file keeps the classic layout with a
// rule under the header.
#let theme = (layout: (
  family: "classic",
  header: ctx => {
    base.header(ctx)
    line(length: 100%, stroke: 0.5pt + ctx.tokens.colors.accent)
  },
))
