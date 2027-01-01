//! 固定浅色 01-electric-orbit。掩码、速率和剖面使用不同视觉编码。
use super::*;
use std::fmt::Write as _;

fn color(i: usize) -> String {
    let t = i as f64 / 32.;
    let (a, b, f) = if t <= 1. {
        ([241., 245., 249.], [0., 123., 255.], t)
    } else {
        ([0., 123., 255.], [13., 23., 33.], t - 1.)
    };
    let [r, g, b] = [0, 1, 2].map(|k| (a[k] + f * (b[k] - a[k])).round() as u8);
    format!("#{r:02X}{g:02X}{b:02X}")
}
fn coordinate(x: f64) -> String {
    if x.fract() == 0. {
        x.to_string()
    } else {
        format!("{x:.6}")
    }
}

fn num(x: f64) -> String {
    if x == 0. {
        return "0".into();
    }
    if (0.01..1000.).contains(&x.abs()) {
        format!("{x:.4}")
    } else {
        format!("{x:.3e}")
    }
}
fn grid(out: &mut String, p: &Plane, limit: f64) {
    let n = p.xy[0].len();
    let scale = 640 / n;
    write!(out,r##"<g transform="translate(64 208) scale({scale})" shape-rendering="crispEdges"><rect width="{n}" height="{n}" fill="url(#hatch)"/>"##).unwrap();
    let mut groups: Vec<String> = vec![String::new(); 65];
    for (k, r) in p.pixels.iter().enumerate() {
        if let Some(r) = r {
            let index = (64. * (r.speed() / limit).sqrt()).round() as usize;
            write!(groups[index], "M{} {}h1v1h-1Z", k % n, n - 1 - k / n).unwrap();
        }
    }
    for (i, path) in groups.iter().enumerate().filter(|(_, p)| !p.is_empty()) {
        write!(out, r#"<path fill="{}" d="{path}"/>"#, color(i)).unwrap();
    }
    let y = 848. - (p.row as f64 + 0.5) * scale as f64;
    write!(out,r##"</g><path d="M56 {y}H712" stroke="#FCFDFE" stroke-width="4"/><path d="M56 {y}H712" stroke="#C01C34" stroke-width="2" stroke-dasharray="8 5"/>
<text x="64" y="878">x　{} → {}</text><text x="704" text-anchor="end" y="878">y ↑　{} → {}</text>"##,
        coordinate(p.xy[0][0]),coordinate(p.xy[0][n-1]),coordinate(p.xy[1][0]),coordinate(p.xy[1][n-1])).unwrap();
    for i in 0..65 {
        write!(
            out,
            r#"<rect x="{}" y="900" width="7" height="12" fill="{}"/>"#,
            64 + 7 * i,
            color(i)
        )
        .unwrap();
    }
    write!(out,r##"<text x="64" y="938">0</text><text x="291.5" y="938" text-anchor="middle">{}</text><text x="519" y="938" text-anchor="end">{}</text><rect x="560" y="896" width="24" height="20" fill="url(#hatch)"/><text x="596" y="913">域外或掩去</text>"##,num(limit/4.),num(limit)).unwrap();
}

const SERIES: [(&str, &str); 4] = [
    ("#006CE0", "none"),
    ("#E00400", "9 4"),
    ("#176E55", "3 4"),
    ("#122A44", "none"),
];

fn chart(out: &mut String, p: &Plane, top: f64, channels: &[usize]) {
    let line = p.profile();
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for v in line.iter().flatten() {
        for &c in channels {
            lo = lo.min(v.values[c]);
            hi = hi.max(v.values[c]);
        }
    }
    if lo == hi {
        lo -= 0.5;
        hi += 0.5;
    }
    let x = |i: usize| 880. + 552. * i as f64 / (line.len() - 1) as f64;
    let step = x(1) - x(0);
    for (i, r) in line.iter().enumerate() {
        if r.is_none() {
            write!(
                out,
                r##"<rect x="{}" y="{top}" width="{}" height="200" fill="url(#hatch)"/>"##,
                x(i) - step / 2.,
                step + 0.1
            )
            .unwrap();
        }
    }
    for t in 0..=4 {
        let y = top + 50. * t as f64;
        write!(out,r##"<path d="M880 {y}h552" stroke="#C9D0D8"/><text class="tick" x="866" y="{}" text-anchor="end">{}</text>"##,y+6.,num(hi-(hi-lo)*t as f64/4.)).unwrap();
        let i = (line.len() - 1) * t / 4;
        write!(
            out,
            r#"<text class="tick" x="{}" y="{}" text-anchor="middle">{}</text>"#,
            x(i),
            top + 226.,
            coordinate(p.xy[0][i])
        )
        .unwrap();
    }
    for &c in channels {
        let (ink, dash) = SERIES[c];
        let mut path = String::new();
        let mut pen = false;
        for (i, s) in line.iter().enumerate() {
            if let Some(r) = s {
                let cmd = if pen { 'L' } else { 'M' };
                let y = top + 200. * (hi - r.values[c]) / (hi - lo);
                write!(path, "{cmd}{:.2} {y:.2}", x(i)).unwrap();
                if !pen && line.get(i + 1).is_none_or(Option::is_none) {
                    write!(
                        out,
                        r#"<circle cx="{}" cy="{y}" r="2" fill="{ink}"/>"#,
                        x(i)
                    )
                    .unwrap();
                }
                pen = true;
            } else {
                pen = false;
            }
        }
        write!(out,r#"<path d="{path}" fill="none" stroke="{ink}" stroke-width="2.5" stroke-dasharray="{dash}" stroke-linejoin="round"/>"#).unwrap();
    }
}

pub fn render(p: &Plane, tag: &str, caption: &str, limit: f64) -> io::Result<String> {
    if !limit.is_finite() || limit <= 0. || !p.profile().iter().any(Option::is_some) {
        return Err(io::Error::other("无法绘制空剖面或无效色标"));
    }
    let logo = include_str!("../d16-report/horizontal-primary.svg").replace("\r\n", "\n");
    let logo = logo[logo.find("<svg ").unwrap()..]
        .trim()
        .replace(
            "width=\"810\" height=\"180\"",
            "x=\"1180\" y=\"49\" width=\"260\" height=\"57.78\"",
        )
        .replace("stroke=\"#002044\"", "stroke=\"#E00400\"")
        .replace("#007bff", "#006CE0")
        .replace("#002044", "#122A44");
    let (title, units, credit) = if p.sdf.is_some() {
        (
            "障碍方腔",
            "数组索引",
            "BGLab · FlowBench    /    X0 > 0    /    CC BY-NC 4.0",
        )
    } else {
        (
            "非结构网格",
            "原始坐标",
            "SAIS · Aneumo    /    CellData    /    CC BY-NC-ND 4.0",
        )
    };
    let mut out = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1504" height="1016" viewBox="0 0 1504 1016" role="img" aria-labelledby="head desc">
<title id="head">{title} · {caption}</title><desc id="desc">左侧显示速率，红虚线为剖面。右侧为速度三分量与压力原值，斜纹位置不参与连线。</desc>
<defs><linearGradient id="arc"><stop stop-color="#007BFF" stop-opacity="0"/><stop offset=".5" stop-color="#007BFF" stop-opacity=".18"/><stop offset="1" stop-color="#FF3733" stop-opacity="0"/></linearGradient>
<pattern id="hatch" width="8" height="8" patternUnits="userSpaceOnUse"><rect width="8" height="8" fill="#F1F5F9"/><path d="M0 8L8 0" stroke="#C9D0D8" stroke-width="1"/></pattern></defs>
<style>text{{font:18px Arial,"Microsoft YaHei",sans-serif;fill:#122A44}}.h{{font-size:24px;font-weight:bold}}.tick{{font:16px Consolas,monospace}}.tag{{font:bold 18px Consolas,monospace;letter-spacing:1px;fill:#006CE0}}</style>
<rect width="1504" height="1016" fill="#FCFDFE"/><path d="M380 -35 Q830 173 1280 -32" fill="none" stroke="url(#arc)" stroke-width="3"/>
<text class="tag" x="64" y="52">{tag}</text><text x="62" y="111" style="font-size:40px;font-weight:bold">{title}</text>
<text class="h" x="360" y="108">{caption}</text>{logo}
<text x="64" y="178" class="h">速率切片</text><text x="704" y="177" text-anchor="end">{units}　z = {}　 /　平方根色标</text>
<text x="792" y="178" class="h">沿 x 的速度分量</text>
<text x="1440" y="177" text-anchor="end">剖面　y = {}</text>
<text x="792" y="558" class="h">压力原值</text><text x="1440" y="557" text-anchor="end">零点与单位待核</text>
<text x="1440" y="899" text-anchor="end">横轴为 x　 /　剖面纵轴按单图定标</text>
<path d="M64 958H1440" stroke="#C9D0D8"/><text x="64" y="992">{credit}</text>
<text x="1440" y="992" text-anchor="end" fill="#845A0B" style="fill:#845A0B">发现集　 /　仅限本地非商业研究</text>"##,
        coordinate(p.z),
        coordinate(p.xy[1][p.row])
    );
    for (i, label) in ["u", "v", "w"].iter().enumerate() {
        let (ink, dash) = SERIES[i];
        write!(out,r#"<g transform="translate({} 215)"><path d="M0 0h36" stroke="{ink}" stroke-width="3" stroke-dasharray="{dash}"/><text x="46" y="6">{label}</text></g>"#,880+i*110).unwrap();
    }
    grid(&mut out, p, limit);
    chart(&mut out, p, 252., &[0, 1, 2]);
    chart(&mut out, p, 608., &[3]);
    out.push_str("</svg>\n");
    Ok(out)
}
