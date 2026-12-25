Status: implemented (M1)

# ui.rs

## Layout
```
      Usage    Temp
CPU    23 %   45 °C
GPU     5 %   41 °C
```

## Rules
- Redraw in place with ANSI codes to avoid flicker.
- Hide the cursor while running and restore it on exit.
- Missing values show `N/A`, keeping columns aligned.

## Interface
- `Reading { usage: Option<f32>, temp: Option<f32> }`: one row of values.
- `render(cpu: Reading, gpu: Reading) -> String`: three lines, each ending in clear-to-end-of-line.

## Required tests
- Rendering with all values, and with `None` values, keeps the columns aligned.
