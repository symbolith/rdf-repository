---
aliases:
  - Visualize the exported graph from RDF Repository
type:
  - "[Type Act](20260608023505)"
hasState: intended
isPartOf:
  - "[Project Implement RDF Repository](01M3N4VNX5Z34YXD1TD5B2W189)"
hasIntent: "Visualize the graph RDF Repository exports."
hasInput:
  - "[Software RDF Repository](20260409165529)"
vetting: unread
---

- [ ] Get the links right
- [ ] Make references optional

Test the visualization with each of these:

- [RickView](https://github.com/KonradHoeffner/rickview)
- [Graph Explorer](https://github.com/aws/graph-explorer)
- [MatGUI](https://github.com/Matdata-eu/MatGUI), hosted at [matgui.matdata.eu](https://matgui.matdata.eu/)
- [Ontosphere](https://github.com/ThHanke/ontosphere)

Test faceted search with each of these:

- [Sparnatural](https://github.com/sparna-git/Sparnatural)
- [Sparnatural-form](https://github.com/sparna-git/Sparnatural-form)
- [LinkedDataHub](https://github.com/AtomGraph/LinkedDataHub)

## Follows

<!-- dataview-serializer-js:
const current = dv.current();
const pages = dv.pages();
const refers = (value, id) => String(value).replaceAll(".md)", ")").includes("(" + id + ")");
const places = pages.where(page => refers(page.type, "20260608023514")).array();
const outputs = (act, place) => refers(act.hasOutputPlace, place.file.name) || refers(act.hasOutputMapPlace, place.file.name) || refers(act.hasOutput, place.file.name)
  || refers(place.isOutputPlaceOf, act.file.name) || refers(place.isOutputOf, act.file.name);
const inputs = (act, place) => refers(act.hasInputPlace, place.file.name) || refers(act.hasInputCollectPlace, place.file.name) || refers(act.hasInput, place.file.name)
  || refers(place.isInputPlaceOf, act.file.name) || refers(place.isInputOf, act.file.name);
const follows = (later, earlier) => refers(later.follows, earlier.file.name)
  || refers(earlier.precedes, later.file.name)
  || places.some(place => outputs(earlier, place) && inputs(later, place));
dv.paragraph(pages
  .where(page => follows(current, page))
  .sort(page => page.file.aliases[0])
  .map(page => "- [" + page.file.aliases[0] + "](" + page.file.name + ")" + (page.hasState ? ": " + String(page.hasState).toLowerCase() : ""))
  .join("\n"));
 -->

## Precedes

<!-- dataview-serializer-js:
const current = dv.current();
const pages = dv.pages();
const refers = (value, id) => String(value).replaceAll(".md)", ")").includes("(" + id + ")");
const places = pages.where(page => refers(page.type, "20260608023514")).array();
const outputs = (act, place) => refers(act.hasOutputPlace, place.file.name) || refers(act.hasOutputMapPlace, place.file.name) || refers(act.hasOutput, place.file.name)
  || refers(place.isOutputPlaceOf, act.file.name) || refers(place.isOutputOf, act.file.name);
const inputs = (act, place) => refers(act.hasInputPlace, place.file.name) || refers(act.hasInputCollectPlace, place.file.name) || refers(act.hasInput, place.file.name)
  || refers(place.isInputPlaceOf, act.file.name) || refers(place.isInputOf, act.file.name);
const follows = (later, earlier) => refers(later.follows, earlier.file.name)
  || refers(earlier.precedes, later.file.name)
  || places.some(place => outputs(earlier, place) && inputs(later, place));
dv.paragraph(pages
  .where(page => follows(page, current))
  .sort(page => page.file.aliases[0])
  .map(page => "- [" + page.file.aliases[0] + "](" + page.file.name + ")" + (page.hasState ? ": " + String(page.hasState).toLowerCase() : ""))
  .join("\n"));
 -->


