#import "/.cac/base.typ" as base

// The rirekisho theme: a JIS-style 履歴書 form built on the form family.
// CJK glyphs come from the theme's fonts/ directory; dates render in 和暦
// (Reiwa) computed against the document date setting; the fixed grid and
// allowed/requires lists follow the form contract.

#let jp = "Noto Sans JP"

// 和暦 comes from the view, not from era maths here: `era_period` carries
// the formatter's spellings (era boundaries by month, 元年, 西暦 before
// Meiji), so this theme keeps no second era table.

#import "components/rows.typ": rows

// The fixed grid: 平成/令和 era column omitted for space, standard
// 履歴書 rows. The form family rejects, by name, sections it cannot place.
#let rirekisho-document(ctx) = {
  let body = ctx.styles.body
  set document(title: "履歴書 — " + ctx.cv.profile.name, author: ctx.cv.profile.name)
  set page(paper: ctx.page.paper, margin: (top: 14mm, bottom: 14mm, left: 12mm, right: 12mm))
  set text(font: (name: jp), size: body.font_size, fill: rgb("111111"))
  set par(leading: body.line_spacing, spacing: body.paragraph_spacing)

  // The form family checks `requires` and `allowed` (below) before this
  // hook runs; furigana is an open profile field, so it is checked here.
  let furigana = ctx.cv.profile.fields.at("furigana", default: none)
  if furigana == none {
    panic("this form requires profile `furigana` (フリガナ)")
  }

  // 氏名 block: furigana line, name, photo cell right. The cell is the
  // JIS 30 × 40 mm portrait; the photo is cropped to fill it.
  let photo = if ctx.cv.profile.photo != none {
    box(width: 30mm, height: 40mm, clip: true, stroke: 0.5pt + rgb("888888"),
      image("/" + ctx.cv.profile.photo, width: 30mm, height: 40mm, fit: "cover"))
  } else {
    box(width: 30mm, height: 40mm, stroke: 0.5pt + rgb("888888"))[ ]
  }
  grid(
    columns: (1fr, 30mm),
    column-gutter: 1em,
    align(top, {
      text(size: 0.8em)[フリガナ: #furigana]
      v(0.1em)
      text(size: 1.5em, weight: "bold")[#ctx.cv.profile.name]
      v(0.3em)
      if ctx.cv.profile.address != none {
        let a = ctx.cv.profile.address
        text(size: 0.9em)[
          #if a.at("postal_code", default: none) != none [〒#a.at("postal_code") ]
          #if a.at("city", default: none) != none [#a.at("city") ]
        ]
      }
    }),
    align(top, photo),
  )
  v(0.5em)
  line(length: 100%, stroke: 1pt + rgb("111111"))
  v(0.8em)

  // 日付: the 和暦 spelling of the document_date setting, computed by the
  // renderer (deterministic builds never read the clock). Without a
  // document date the line is omitted instead of failing the build.
  let dated = json("/.cac/document-date.json")
  if dated.at("era", default: none) != none {
    align(right, text(size: 0.9em)[#(dated.era)現在])
    v(0.6em)
  }

  // Sections as labeled fixed rows, the same rows the certifications
  // component draws.
  for section in ctx.cv.sections {
    rows(ctx, section)
  }
}

#let theme = (
  layout: (
    family: "form",
    document: rirekisho-document,
    // Section kinds, never titles: a `languages` section has the kind
    // `language`, and `certifications` is this theme's own component.
    requires: (sections: ("education", "certifications", "language"), profile: ("photo",)),
    allowed: ("education", "certifications", "language"),
  ),
)
