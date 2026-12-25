# 0002. The kit is a package of its own, and the only way to draw

**Status:** accepted, phase 1.

## Situation

Fifty-nine screens will be built over ten phases. If each one draws its own buttons and rows, they drift apart.

## Decision

`design-system/` is the package `@cuebrook/ui`. The app imports it and draws with nothing else; its own CSS only places things. Every component has a live
example with its rules, and the same examples are the *Components* view of the app and the material the checks measure.

## Cost

A new pattern takes one more step before it is used. That is the point.
