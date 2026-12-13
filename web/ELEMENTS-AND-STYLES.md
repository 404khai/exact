# Contract elements and styles on the web

The [website guide](AUTHORING.md) shows how to publish an app. Each row below gives the web projection for an authored element or style.

## Using elements and styles

Use a Contract `keyframes` declaration and the `animation` shorthand on a standalone page. For example, `animation="appear 200ms ease-out both"` plays the rule named `appear`. A state binding can switch between that shorthand and `"none"`. The browser runs the animation, so a page with only a constant animation can ship zero JavaScript. See the [two-animation example](../contract/corpus/keyframes.contract).

- For a static list, use `column role="list"` and give each row `role="listitem"`.
- To fill a compact cell with a native color well, set the color input’s `appearance="none" padding=0 border-width=0`, give it the cell’s width and height, and set `border-width=0` inside its `::color-swatch` block.
- Use `::selection` with `color` and `background-color` on the editor that owns a selection theme. For a scrolling panel, `scrollbar-color="rail.ink transparent"` sets the thumb and track. These colors accept Forma color tokens, inherit through the subtree and yield to forced colors.
- A native range input accepts `height` and `background-color` in `::slider-track`, `background-color` in `::slider-fill`, and `width`, `background-color` and `box-shadow` in `::slider-thumb`. Use `:hover::slider-thumb` and `:active::slider-thumb` to change the shadow while the range is hovered or dragged. The thumb is round. Its width sets the diameter. The fill follows the current value and bounds, including updates from another control.
- For a field label, use adjacent `text` with an `id` and set `aria-labelledby` on the field.
- Use `input type="text"` for a single line and `textarea` for multiple lines.
- For a heading with a related link, place the `link` beside the heading.
- To change a hover color with selection, declare a Forma token such as `tool-hover` with values for `selection=idle` and `selection=selected`. Set `-exact-mode=(on ? "selection=selected" : "selection=idle")` on the button and use `background-color="var(--tool-hover)"` in its `:hover` block.
- For light and dark colours, write a `light-dark(light, dark)` pair and leave `color-scheme` unset to inherit the scheme. Use a single `light` or `dark` to fix a subtree's scheme, or call `setScheme("system" | "light" | "dark")` inside an action to build a theme toggle. Form controls inherit browser defaults unless you set `background-color`/`color`, and `disabled` buttons with an explicit `background-color` need authored `opacity`.
- Show times as formatted `text`. Use `markup="markdown"` on constant text (or baked static `data` fields). Write numeric `line-height` without quotes. Local `assets/*` `image` tags emit intrinsic `width`/`height` (PNG/JPEG/WebP/GIF) with responsive `auto` CSS when one axis is set; pass `loading="eager"` for above-the-fold hero images. Omit unsupported CSS such as `text-underline-offset`. Reserved type name: `routes` declares `Entry`; common helpers include `parseNumber`, `toFixed`, `sum`, `first`, `round`, `min`, `max`, `slice`, `split`, `filter`, `map`, `concat`, `includes`, `trim`, `toLowerCase`.
- `content-visibility` (`visible` or `auto`) and `contain-intrinsic-height` (`none` or `auto <n>px`) are written to the web as authored and read by no other host: a native list is the platform's and lays out only what it shows. While a browser skips a row, the row is clipped to its box and sized by the declared length, so a row that paints outside itself, or whose real height differs from the declaration, differs between the web and a native host; the author who writes them answers for that.

Use `clip-path="inset(50%)"` to clip a whole box while preserving its layout size. Partial insets and other basic shapes also clip pointer hits.

<!-- Generated admission table -->

| Contract element | Web projection |
|---|---|
| `card`, `container` | Contract spelling — a box is `view` (or `column`, `row`), styled by a `style` declared in this file. |
| `divider` | Contract spelling — a divider is `hr`. |
| `div` | Contract spelling — a flex container is `column` or `row`, and a plain box `view`. |
| `grid` | Contract spelling — a grid is `view display="grid"` with `grid-template-columns`, or a `column` of `row`s. |
| `heading` | Contract spelling — a heading is `h1` (to `h6` for the level). |
| `flex`, `hstack`, `stack`, `vstack` | Contract spelling — a horizontal stack is `row`, a vertical one `column`. |
| `label` | Contract spelling — a label is `text` beside its field, and the field is named by `aria-label` (or `aria-labelledby` with the text's `id`). |
| `br` | Contract spelling — a line break is a new `text`, or `\n` in a string with `white-space="pre-line"`. |
| `a` | Contract spelling — a link is `link`. |
| `meta`, `title` | Contract spelling — a page's title and description are `head title=… description=…`. |
| `spacer` | Contract spelling — a spacer is `view flex=1` in a `row` or `column`. |
| `icon` | Contract spelling — an icon is `image "symbol:<role>"`, or an `svg`. |
| `img`, `picture` | Contract spelling — an image is `image`. |
| `code`, `paragraph`, `pre`, `small`, `subtitle` | Contract spelling — text is `text`, styled by its attributes (`font-size`, `font-family`, `white-space`). |
| `b`, `i`, `span` | Contract spelling — text is `text`. |
| `details`, `summary` | Contract spelling — there is no `details`: keep `open` in state, show the body `if open`, and toggle it from a `button`. |
| `form` | Contract spelling — there is no `form`: a field's Enter is its `submit` (`input … submit=save`), and a `button`'s `press` acts. |
| `head` | Document metadata |
| `canvas` | Drawing only. Otherwise refused because a drawing surface needs its renderer and lifecycle. |
| `article`, `aside`, `audio`, `button`, `caption`, `dialog`, `em`, `footer`, `h1`, `h2`, `h3`, `h4` | HTML element of the same name |
| `h5`, `h6`, `header`, `hr`, `input`, `li`, `main`, `nav`, `ol`, `option`, `progress`, `section` | HTML element of the same name |
| `select`, `strong`, `table`, `tbody`, `td`, `textarea`, `tfoot`, `th`, `thead`, `tr`, `ul`, `video` | HTML element of the same name |
| `feBlend`, `feColorMatrix`, `feComponentTransfer`, `feComposite`, `feConvolveMatrix`, `feDiffuseLighting`, `feDisplacementMap`, `feDistantLight`, `feDropShadow`, `feFlood`, `feFuncA`, `feFuncB` | Refused. SvgFe projection: filter primitives need their fe tag and lighting child cases. |
| `feFuncG`, `feFuncR`, `feGaussianBlur`, `feMergeNode`, `feMerge`, `feMorphology`, `feOffset`, `fePointLight`, `feSpecularLighting`, `feSpotLight`, `feTile`, `feTurbulence` | Refused. SvgFe projection: filter primitives need their fe tag and lighting child cases. |
| `iframe` | Refused. WebView projection: an embedded document needs its navigation and message policy. |
| `input type="date"` | Refused. control Date projection: calendar inputs need their value and accessibility projection; use a text input. |
| `input type="datetime-local"` | Refused. control DateTimeLocal projection: calendar inputs need their value and accessibility projection; use a text input. |
| `input type="file"` | Refused. control File projection: file needs picker and file-record delivery; use a file-capable host. |
| `input type="radio"` | Refused. control Radio projection: radio needs controlled group selection; use a select. |
| `input type="time"` | Refused. control Time projection: calendar inputs need their value and accessibility projection; use a text input. |
| `time` | Refused. live time formatting needs locale, zone and scheduled updates; use text with formatted content. |
| `dd` | Refused. semantic element dd needs its web cases. |
| `dl` | Refused. semantic element dl needs its web cases. |
| `dt` | Refused. semantic element dt needs its web cases. |
| `circle`, `clipPath`, `defs`, `ellipse`, `filter`, `foreignObject`, `g`, `line`, `linearGradient`, `marker`, `mask`, `path` | SVG element of the same name |
| `pattern`, `polygon`, `polyline`, `radialGradient`, `rect`, `stop`, `svg`, `symbol`, `tspan`, `use` | SVG element of the same name |
| `link` | `<a>` |
| `blockquote`, `box`, `column`, `list`, `p`, `row`, `scroll`, `text`, `view`, `widget-surface` | `<div>` |
| `remote-surface` | `<exact-slot>` |
| `image` | `<img>` |
| `input type="checkbox"`, `input type="range"` | `<input>` |

| Contract style | Web projection |
|---|---|
| `--exact-safe-area-inset-bottom`, `--exact-safe-area-inset-left`, `--exact-safe-area-inset-right`, `--exact-safe-area-inset-top`, `-webkit-text-stroke-color`, `-webkit-text-stroke-width`, `accent-color`, `align-content`, `align-items`, `align-self`, `animation`, `appearance` | CSS property of the same name |
| `aspect-ratio`, `backdrop-filter`, `backface-visibility`, `background-attachment`, `background-clip`, `background-color`, `background-image`, `border-bottom-color`, `border-bottom-left-radius`, `border-bottom-right-radius`, `border-bottom-style`, `border-bottom-width` | CSS property of the same name |
| `border-left-color`, `border-left-style`, `border-left-width`, `border-right-color`, `border-right-style`, `border-right-width`, `border-spacing`, `border-top-color`, `border-top-left-radius`, `border-top-right-radius`, `border-top-style`, `border-top-width` | CSS property of the same name |
| `bottom`, `box-shadow`, `box-sizing`, `break-after`, `break-before`, `break-inside`, `caret-color`, `clip-path`, `clip-rule`, `color-interpolation-filters`, `color-scheme`, `color` | CSS property of the same name |
| `column-count`, `column-fill`, `column-gap`, `column-rule-color`, `column-rule-style`, `column-rule-width`, `column-width`, `contain-intrinsic-height`, `content-visibility`, `corner-shape`, `cursor`, `cx` | CSS property of the same name |
| `cy`, `direction`, `display`, `dominant-baseline`, `dynamic-range-limit`, `field-sizing`, `fill-opacity`, `fill-rule`, `fill`, `filter`, `flex-basis`, `flex-direction` | CSS property of the same name |
| `flex-grow`, `flex-shrink`, `flex-wrap`, `flood-color`, `flood-opacity`, `font-family`, `font-optical-sizing`, `font-size`, `font-stretch`, `font-style`, `font-variant-ligatures`, `font-variant-numeric` | CSS property of the same name |
| `font-weight`, `grid-auto-flow`, `grid-column`, `grid-row`, `grid-template-columns`, `grid-template-rows`, `height`, `hyphens`, `image-rendering`, `inset-block-end`, `inset-block-start`, `inset-inline-end` | CSS property of the same name |
| `inset-inline-start`, `interpolate-size`, `isolation`, `justify-content`, `justify-items`, `left`, `letter-spacing`, `lighting-color`, `line-height`, `margin-bottom`, `margin-left`, `margin-right` | CSS property of the same name |
| `margin-top`, `marker-end`, `marker-mid`, `marker-start`, `mask-type`, `mask`, `max-height`, `max-width`, `min-height`, `min-width`, `mix-blend-mode`, `object-fit` | CSS property of the same name |
| `opacity`, `order`, `orphans`, `outline-color`, `outline-offset`, `outline-style`, `outline-width`, `overflow-wrap`, `overflow-x`, `overflow-y`, `overscroll-behavior-x`, `overscroll-behavior-y` | CSS property of the same name |
| `padding-bottom`, `padding-left`, `padding-right`, `padding-top`, `paint-order`, `perspective-origin`, `perspective`, `pointer-events`, `position`, `r`, `resize`, `right` | CSS property of the same name |
| `rotate`, `row-gap`, `rx`, `ry`, `scale`, `scroll-behavior`, `scroll-margin-bottom`, `scroll-margin-left`, `scroll-margin-right`, `scroll-margin-top`, `scroll-padding-bottom`, `scroll-padding-left` | CSS property of the same name |
| `scroll-padding-right`, `scroll-padding-top`, `scroll-snap-align`, `scroll-snap-stop`, `scroll-snap-type`, `scroll-timeline-axis`, `scrollbar-width`, `shape-margin`, `stop-color`, `stop-opacity`, `stroke-dasharray`, `stroke-dashoffset` | CSS property of the same name |
| `stroke-linecap`, `stroke-linejoin`, `stroke-miterlimit`, `stroke-opacity`, `stroke-width`, `stroke`, `text-align`, `text-anchor`, `text-box-edge`, `text-box-trim`, `text-decoration-line`, `text-indent` | CSS property of the same name |
| `text-overflow`, `text-transform`, `text-wrap-style`, `top`, `touch-action`, `transform-box`, `transform-origin`, `transform`, `transition`, `user-select`, `vector-effect`, `view-timeline-axis` | CSS property of the same name |
| `visibility`, `white-space`, `widows`, `width`, `x`, `y`, `z-index` | CSS property of the same name |
| `-webkit-text-stroke`, `border-bottom`, `border-color`, `border-left`, `border-radius`, `border-right`, `border-style`, `border-top`, `border-width`, `border`, `column-rule`, `columns` | Expands to CSS longhands |
| `flex`, `font`, `gap`, `inset`, `margin-block`, `margin-inline`, `margin`, `marker`, `overflow`, `overscroll-behavior`, `padding-block`, `padding-inline` | Expands to CSS longhands |
| `padding`, `scroll-margin`, `scroll-padding`, `text-box` | Expands to CSS longhands |
| `-exact-mode` | Forma mode selection |
| `::placeholder color` | Literal color on the control’s CSS state or part |
| `press_background_color`, `press_color`, `press_cursor`, `press_scale` | No direct style attribute |
| `-webkit-font-smoothing` | Refused by the CSS projector (-webkit-font-smoothing affects macOS rasterization; this browser comparison cannot qualify it on Linux) |
| `-exact-content-transition`, `-exact-control-size`, `-exact-corner-style`, `-exact-glass-tint`, `-exact-hit-slop-bottom`, `-exact-hit-slop-left`, `-exact-hit-slop-right`, `-exact-hit-slop-top`, `-exact-hit-slop`, `-exact-hover-effect`, `-exact-safe-area-ignore`, `-exact-safe-area` | Refused by the CSS projector (a native host's behaviour, with no CSS property) |
| `-exact-scroll-edge-effect`, `-exact-smart-invert`, `-exact-symbol-effect`, `-exact-symbol-palette`, `-exact-symbol-rendering`, `-exact-symbol-value`, `-exact-tint-adjustment` | Refused by the CSS projector (a native host's behaviour, with no CSS property) |
| `-exact-press-haptic`, `-exact-press-opacity-to`, `-exact-press-opacity` | Refused by the CSS projector (a pressed look the host applies while a press is held) |
| `font-feature-settings`, `font-variation-settings`, `mask-image`, `position-try-fallbacks`, `shape-outside`, `text-shadow` | Refused by the CSS projector (a structured value needing a dedicated CSS printer and browser cases) |
| `wrap-flow` | Refused by the CSS projector (absolute exclusions need layout integration; Chrome does not implement wrap-flow) |
| `vertical-align` | Refused by the CSS projector (inline image and atom paint rows need the paragraph atom projection) |
| `-exact-drag-timeline`, `-exact-exit-animation`, `-exact-layout-transition`, `-exact-translate-velocity` | Refused by the CSS projector (motion the engine runs; a static page carries none) |
| `position-area` | Refused by the CSS projector (popover placement needs invoker and anchor-positioning browser cases) |
| `-exact-fit` | Refused by the CSS projector (text shrinking needs measured font scaling; CSS has no equivalent property) |
| `-exact-animation-trigger`, `animation-range`, `animation-timeline`, `scroll-timeline-name`, `timeline-scope`, `view-timeline-inset`, `view-timeline-name` | Refused by the CSS projector (timeline values need an animated target and scroll-driven browser cases) |
| `scroll-timeline` | Refused by the CSS projector (timeline values need an animated target and scroll-driven browser cases), `scroll-timeline-axis` |
| `view-timeline` | Refused by the CSS projector (timeline values need an animated target and scroll-driven browser cases), `view-timeline-axis` |
| `translate` | Refused by the CSS projector (translation needs its pixel and percentage rows combined) |
| `zoom` | Refused by the CSS projector (zoom is admitted only on WebView, whose navigation and message policy is not projected) |
| `line-clamp` | `-webkit-line-clamp` |
| `animation-delay`, `animation-direction`, `animation-duration`, `animation-fill-mode`, `animation-iteration-count`, `animation-name`, `animation-play-state`, `animation-timing-function` | `animation` |
| `-exact-tint-color` | `color` |
| `outline` | `outline-style` |
| `text-decoration` | `text-decoration-line` |
| `text-wrap` | `text-wrap-style` |
