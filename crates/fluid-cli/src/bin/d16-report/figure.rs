//! 固定浅色版。颜色来自 spacelibre VI 01-electric-orbit，标志使用源 SVG 轮廓。
use super::{Run, colour};
use std::{fmt::Write, io};

const SERIES: [(&str, &str); 4] = [
    ("#006CE0", "none"),
    ("#176E55", "10 5"),
    ("#845A0B", "3 4"),
    ("#E00400", "14 4 3 4"),
];

fn header() -> String {
    let logo = include_str!("horizontal-primary.svg").replace("\r\n", "\n");
    let logo = logo[logo.find("<svg ").unwrap()..]
        .trim()
        .replace(
            "width=\"810\" height=\"180\"",
            "x=\"1196\" y=\"39\" width=\"260\" height=\"57.78\"",
        )
        .replace("stroke=\"#002044\"", "stroke=\"#E00400\"")
        .replace("#007bff", "#006CE0")
        .replace("#002044", "#122A44");
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1520 1056" width="1520" height="1056" role="img" aria-labelledby="heading description">
<title id="heading">三维顶盖驱动方腔的中面速度与中心线剖面</title>
<desc id="description">左图为 Re 100 的中面速率与面内方向，右图为四个雷诺数的三个速度分量沿中心线的变化。源数据为 Li 发布的 OpenFOAM 参考场。</desc>
<style>text{{font:18px Arial,"Microsoft YaHei",sans-serif;fill:#122A44}}.h{{font-size:25px;font-weight:bold}}.small{{font-size:16px}}.tag{{font:bold 18px Consolas,monospace;fill:#006CE0;letter-spacing:1px}}.tick{{font:16px Consolas,monospace;fill:#122A44}}</style>
<rect width="1520" height="1056" fill="#FCFDFE"/>
<defs><linearGradient id="arc"><stop stop-color="#007BFF" stop-opacity="0"/><stop offset=".55" stop-color="#007BFF" stop-opacity=".20"/><stop offset="1" stop-color="#FF3733" stop-opacity="0"/></linearGradient></defs>
<path d="M470 0 Q905 242 1290 -50" fill="none" stroke="url(#arc)" stroke-width="3"/>
<text class="tag" x="64" y="44">FLUIDSOLVER  /  D16     •     OPENFOAM     /     48³</text>
<text x="62" y="102" style="font-size:42px;font-weight:bold">三维顶盖驱动方腔</text>
<text x="460" y="97" style="font-size:22px">中面速度与中心线剖面</text>
{logo}
<path d="M64 132H1456 M778 168V954 M64 978H1456" stroke="#C9D0D8"/>
<text class="h" x="64" y="181">中面速率</text><text x="218" y="181">Re = 100　·　z/L = 0.5</text>
<text class="h" x="816" y="181">中心线速度</text>
"##
    )
}

fn heatmap(svg: &mut String, run: &Run) -> io::Result<()> {
    let mut tiles = vec![String::new(); 129];
    let mut arrows = String::new();
    for (idx, p) in run.fields.slice.iter().enumerate() {
        let speed = p.u.hypot(p.v).hypot(p.w);
        if !(0.0..=1.0).contains(&speed) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "速率超出预设色标",
            ));
        }
        let band = (speed.sqrt() * 128.).round() as usize;
        let (i, j) = (idx % 48, idx / 48);
        let (x, y) = (100 + 13 * i, 236 + 13 * (47 - j));
        write!(tiles[band], "M{x} {y}h13v13h-13Z").unwrap();
        if i % 4 == 2 && j % 4 == 2 && p.u.hypot(p.v) > 1e-6 {
            let ink = if band >= 64 { "#FCFDFE" } else { "#0D1721" };
            let angle = (-p.v).atan2(p.u).to_degrees();
            writeln!(arrows,r#"<path transform="translate({x}.5 {y}.5) translate(6 6) rotate({angle:.2})" d="M-11 0H10M4 -4L10 0L4 4" stroke="{ink}"/>"#).unwrap();
        }
    }
    svg.push_str("<g shape-rendering=\"crispEdges\">");
    for (n, path) in tiles.iter().enumerate() {
        if !path.is_empty() {
            writeln!(
                svg,
                r#"<path fill="{}" d="{path}"/>"#,
                colour((n as f64 / 128.).powi(2))
            )
            .unwrap();
        }
    }
    for b in 0..=128 {
        let x = 100. + 624. * b as f64 / 129.;
        writeln!(
            svg,
            r#"<rect x="{x:.3}" y="923" width="4.85" height="13" fill="{}"/>"#,
            colour((b as f64 / 128.).powi(2))
        )
        .unwrap();
    }
    svg.push_str("</g>");
    writeln!(svg,r##"<g fill="none" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round">{arrows}</g>
<path d="M100 224H724l-10 -5m10 5l-10 5" stroke="#006CE0" stroke-width="3" fill="none"/>
<text x="410" y="215" text-anchor="middle" class="small">顶盖向右　1 m/s</text>
<text x="25" y="548" text-anchor="middle" transform="rotate(-90 25 548)">y/L</text>
<text x="412" y="910" text-anchor="middle">x/L</text>"##).unwrap();
    for i in 0..=4 {
        let x = 100 + 156 * i;
        let y = 860 - 156 * i;
        let f = f64::from(i) / 4.;
        writeln!(svg,r#"<g class="ticks"><text x="{x}" y="884" text-anchor="middle" class="tick">{f:.2}</text><text x="89" y="{}" text-anchor="end" class="tick">{f:.2}</text><text x="{x}" y="957" text-anchor="middle" class="tick">{:.4}</text></g>"#,y+5,f*f).unwrap();
    }
    Ok(())
}

fn profiles(svg: &mut String, runs: &[Run]) {
    for (idx, (run, (ink, dash))) in runs.iter().zip(SERIES).enumerate() {
        let x = 997 + 121 * idx;
        writeln!(svg,r#"<path stroke="{ink}" stroke-width="3" stroke-dasharray="{dash}" d="M{x} 176h29"/><text class="small" x="{}" y="182">Re {}</text>"#,x+34,run.re).unwrap();
    }
    for (series, (label, axis)) in [("u / U", "y/L"), ("v / U", "x/L"), ("w / U", "z/L")]
        .iter()
        .enumerate()
    {
        let top = 234 + 258 * series;
        let peak = runs
            .iter()
            .flat_map(|run| &run.fields.profiles[series])
            .map(|s| s.linear.abs())
            .fold(0.0, f64::max);
        let bound = [
            0.005, 0.01, 0.02, 0.04, 0.06, 0.08, 0.10, 0.15, 0.2, 0.3, 0.4, 0.5, 0.6, 0.8, 1.0,
        ]
        .into_iter()
        .find(|&b| b >= peak)
        .unwrap_or(peak);
        let bottom = top + 160;
        let lo = if series == 0
            && runs
                .iter()
                .flat_map(|r| &r.fields.profiles[series])
                .all(|s| s.linear >= -0.5 * bound)
        {
            -0.5 * bound
        } else {
            -bound
        };
        let map = |v: f64| bottom as f64 - (v - lo) * 160. / (bound - lo);
        writeln!(svg,r#"<text x="820" y="{}" style="font-size:20px;font-weight:bold">{label}</text><text x="1174" y="{}" text-anchor="middle">{axis}</text>"#,top-22,bottom+48).unwrap();
        for i in 0..=4 {
            let x = 892 + 141 * i;
            writeln!(svg,r##"<path stroke="#C9D0D8" d="M{x} {top}V{bottom}"/><text class="tick" text-anchor="middle" x="{x}" y="{}">{:.2}</text>"##,bottom+23,f64::from(i)/4.).unwrap();
        }
        for tick in [lo, 0., bound] {
            let y = map(tick);
            let ink = if tick == 0. { "#627180" } else { "#C9D0D8" };
            writeln!(svg,r#"<path stroke="{ink}" d="M892 {y:.2}H1456"/><text class="tick" text-anchor="end" x="880" y="{:.2}">{tick}</text>"#,y+5.).unwrap();
        }
        for (run, (ink, dash)) in runs.iter().zip(SERIES) {
            write!(svg,r#"<polyline fill="none" stroke="{ink}" stroke-width="2.8" stroke-linejoin="round" stroke-dasharray="{dash}" points=""#).unwrap();
            for p in &run.fields.profiles[series] {
                write!(
                    svg,
                    "{:.3},{:.3} ",
                    892. + 564. * p.coordinate,
                    map(p.linear)
                )
                .unwrap();
            }
            svg.push_str("\"/>\n");
        }
    }
}

pub(super) fn render(runs: &[Run]) -> io::Result<String> {
    let mut svg = header();
    heatmap(&mut svg, &runs[0])?;
    profiles(&mut svg, runs);
    svg.push_str(r##"<text class="small" x="64" y="1007">左图色标为速率 |V| / U，采用平方根刻度。等长箭头只表示面内方向。右图按相邻单元中心线性插值，未补壁面值。</text>
<text class="small" x="64" y="1034">L = 1 m　 ·　 U = 1 m/s　　数据源　Tianyu Li  /  Zenodo 23178513  /  CC BY 4.0　　处理与制图　FluidSolver</text>
</svg>
"##);
    Ok(svg)
}
