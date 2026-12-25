// manual.typ
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

#set document(title: "shiran user manual", author: "shiran")
#let ink = rgb("#152b38")
#let dim = rgb("#415761")
#let edge = rgb("#c6d1d0")
#let rust = rgb("#ae3b13")
#let teal = rgb("#026660")
#let sans = "IBM Plex Sans"
#let mono = "IBM Plex Mono"
#let detail(body) = text(font:mono, size:9pt, weight:600, tracking:0.04em, body)

#set page(
  paper:"a4", margin:(top:25mm, bottom:24mm, x:22mm),
  header-ascent:22%, footer-descent:24%,
  header: {
    grid(columns:(1fr,auto),align:(left+horizon,right+horizon),
      text(font:sans, weight:600, size:16pt)[#emph[shiran] #h(5pt)#text(fill:dim, size:10.5pt, weight:400)[User manual]],
      text(fill:dim, detail[VERSION  @@VERSION@@]))
    v(5pt)
    line(length:100%, stroke:0.55pt + edge)
  },
  footer: context {
    let number = counter(page).get().first()
    let total = counter(page).final().first()
    let sections = query(heading.where(level:1, outlined:true)).filter(h => h.location().page() <= number)
    line(length:100%, stroke:0.5pt + edge)
    v(5pt)
    set text(font:sans, size:9.5pt, fill:dim)
    grid(columns:(1fr,1fr,auto), align:horizon,
      link(<contents>)[Table of contents],
      if sections.len() > 0 {link(sections.last().location(), sections.last().body)},
      [#detail(str(number)) #h(4pt)/#h(4pt) #detail(str(total))])
  },
)
#set text(font:"Liberation Serif", lang:"en", region:"GB", size:11.5pt, fill:ink, hyphenate:false)
#set par(leading:0.6em, spacing:0.77em, justify:false)
#show link: set text(fill:teal)
#show raw: set text(font:mono, size:0.82em)
#show raw.where(block:true): item => block(
  width:100%, fill:rgb("#f0f4f3"), stroke:(left:1.6pt+dim),
  inset:(x:10pt,y:9pt), above:9pt, below:10pt, breakable:false,
  text(font:mono, size:9.25pt, ligatures:false, hyphenate:false, item.text))
#show heading: set text(font:sans, weight:600)
#show heading.where(level:1): set text(size:25pt, tracking:-0.025em)
#show heading.where(level:2): set text(size:18pt, tracking:-0.02em, fill:teal)
#show heading.where(level:3): set text(size:13pt, tracking:-0.01em)
#show heading.where(level:2): set block(above:23pt,below:9pt)
#show heading.where(level:3): set block(above:14pt,below:6pt)
#show heading: set block(sticky:true)
#show table: set text(font:sans,size:10pt)
#show table: set par(leading:0.52em)
#set table(
  stroke:(x,y)=>(bottom:0.5pt+edge), inset:(x:7pt,y:6pt),
  fill:(x,y)=>if y==0 {rgb("#f0f4f3")} else {none},
)
#show table.cell.where(y:0): set text(weight:600,fill:dim,size:9pt)
#let notice(kind,body) = {
  let colour = if kind=="check" {teal} else {rust}
  block(width:100%, fill:colour.lighten(93%), stroke:(left:1.8pt+colour),
    inset:9pt, above:10pt, below:10pt, breakable:false,
    grid(columns:(auto,1fr), gutter:10pt, text(fill:colour,detail(upper(kind))), text(font:sans,size:10.5pt,body)))
}

#heading(level:1,outlined:false,bookmarked:true)[Table of contents] <contents>
#context {
  set text(font:sans)
  set par(spacing:0pt)
  for item in query(heading.where(outlined:true)).filter(h=>h.level<=2) {
    let loc = item.location()
    let major = item.level==1
    let colour = if major {rust} else {dim}
    block(width:100%,above:if major {15pt} else {5pt},below:0pt,sticky:major,
      inset:(left:if major {0pt} else {12pt}),
      link(loc)[
        #text(fill:colour, size:if major {13pt} else {11pt}, weight:if major {600} else {400}, item.body)
        #h(5pt)#box(width:1fr,repeat(gap:2pt,text(size:8pt,fill:edge)[.]))#h(5pt)
        #text(font:mono,fill:colour,size:9pt,str(counter(page).at(loc).first()))
      ])
  }
}
