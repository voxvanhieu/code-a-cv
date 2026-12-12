// One 履歴書 section as labeled fixed rows: the 和暦 period on the left,
// the entry on the right. The rirekisho document draws every section with
// it, and the certifications component is these rows too.

#let rows(ctx, section) = {
  if section.entries.len() == 0 { return }
  let h = ctx.helpers
  block(above: 0.8em, below: 0.4em)[
    #text(size: 1.05em, weight: "bold")[#section.title]
  ]
  line(length: 100%, stroke: 0.5pt + rgb("111111"))
  for entry in section.entries {
    v(0.4em)
    grid(
      columns: (22mm, 1fr),
      column-gutter: 1em,
      align(top, {
        // The formatter's 和暦 spelling of the whole period. A single
        // date has no 和暦 spelling in the view yet, so it shows as the
        // formatted date rather than not at all.
        let era = entry.at("era_period", default: none)
        if era != none { era } else { entry.at("period", default: none) }
      }),
      align(top, {
        h.at("rich")(ctx, entry.primary)
        if entry.secondary != none {
          block[#h.at("rich")(ctx, entry.secondary)]
        }
        for item in entry.metadata {
          block[#h.at("rich")(ctx, item.body)]
        }
        for highlight in entry.at("highlights", default: ()) {
          block[#h.at("rich")(ctx, highlight)]
        }
      }),
    )
    v(0.3em)
  }
  line(length: 100%, stroke: 0.5pt + rgb("999999"))
}
