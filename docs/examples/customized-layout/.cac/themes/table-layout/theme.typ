#import "/.cac/base.typ" as base

// English presentation labels; section titles never select a layout.
#let labels = (
  experience: (period: "Period", details: "Role and organization"),
  education: (period: "Period", details: "Qualification and institution"),
  project: (period: "Period", details: "Project"),
  publication: (period: "Date", details: "Publication"),
)

#let section(ctx, section) = {
  let kind = base.table_kind(section)
  if kind == "skill-group" { base.section_labels(ctx, section) }
  else if kind != none { base.section_table(ctx, section, headers: labels.at(kind)) }
  else { base.section_flow(ctx, section) }
}

#let section-heading(ctx, section) = {
  (ctx.components.heading)(ctx, 2, [#section.title])
  line(length: 100%, stroke: 1pt + ctx.tokens.colors.accent)
}

// Style values (fonts, heading sizes, spacing, page) are in theme.toml.
// The layout keeps the base entry hooks so entries stay full width.
#let theme = (layout: (
  family: "classic",
  section: section,
  section_heading: section-heading,
  entry: base.entry_flow,
  entry_details: base.entry_details,
))
