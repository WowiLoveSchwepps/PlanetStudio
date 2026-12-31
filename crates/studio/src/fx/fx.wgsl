// Effets animés du décor (voir `fx/xml.rs` et `fx/fxd.rs`), repris du visualiseur de cartes
// PlanetSideLocal : une particule = un carré (6 sommets), ou pour un faisceau un ruban de 6 sommets
// par segment, calculée à partir de son numéro, de l'objet qui joue l'effet et du temps de la
// timeline, sans état. Suit les déclarations communes de `SHADER` (`render.rs`).

// Unité de l'image : les shaders du jeu donnent une luminance (× 1 / point blanc à l'image) ; la
// scène du studio compte 1 pour `sky::SUN_REFERENCE` (12) de ces unités.
const FX_UNIT: f32 = 0.0833333;

struct EmU {
    life: vec4<f32>,
    shape: vec4<f32>,
    smin: vec4<f32>,
    smax: vec4<f32>,
    pos: vec4<f32>,
    rot0: vec4<f32>,
    rot1: vec4<f32>,
    rot2: vec4<f32>,
    vel: vec4<f32>,
    vel2: vec4<f32>,
    acc: vec4<f32>,
    spin: vec4<f32>,
    size: vec4<f32>,
    size2: vec4<f32>,
    col_min: vec4<f32>,
    col_max: vec4<f32>,
    c0s: vec4<f32>,
    c0m: vec4<f32>,
    c0e: vec4<f32>,
    c0d: vec4<f32>,
    c1s: vec4<f32>,
    c1m: vec4<f32>,
    c1e: vec4<f32>,
    c1d: vec4<f32>,
    orbit: vec4<f32>,
    orbit_axis: vec4<f32>,
    inst_spin: vec4<f32>,
    facing: vec4<f32>,
    frame: vec4<f32>,
    light: vec4<f32>,
    grow: vec4<f32>,
    kind: vec4<f32>,
    beam: vec4<f32>,
    off_s: vec4<f32>,
    off_m: vec4<f32>,
    off_e: vec4<f32>,
    fx2: vec4<f32>,
    fx3: vec4<f32>,
    fx4: vec4<f32>,
    f_acc_r: vec4<f32>,
    f_attr: vec4<f32>,
    f_attr2: vec4<f32>,
    f_vort: vec4<f32>,
    f_vort2: vec4<f32>,
    f_vort3: vec4<f32>,
    f_ang: vec4<f32>,
    f_ang_r: vec4<f32>,
    f_ang_c: vec4<f32>,
    f_turb: vec4<f32>,
    f_turb2: vec4<f32>,
    f_col: vec4<f32>,
    f_col2: vec4<f32>,
    f_wind: vec4<f32>,
    f_wacc: vec4<f32>,
    f_wob: vec4<f32>,
    f_wob2: vec4<f32>,
    f_wob3: vec4<f32>,
    f_wob4: vec4<f32>,
    f_rot: vec4<f32>,
    f_rot2: vec4<f32>,
    f_rot3: vec4<f32>,
    f_rot4: vec4<f32>,
    sp_asp: vec4<f32>,
    sp_ox: vec4<f32>,
    sp_oy: vec4<f32>,
    f_misc: vec4<f32>,
    xml: vec4<f32>,
    trail: vec4<f32>,
    once: vec4<f32>,
};
@group(1) @binding(0) var<uniform> em: EmU;
@group(1) @binding(1) var t_col: texture_2d<f32>;
@group(1) @binding(2) var t_bump: texture_2d<f32>;
@group(1) @binding(3) var<storage, read> anchors: array<mat4x4<f32>>;
@group(1) @binding(4) var t_mask: texture_2d<f32>;
// particule-maillage : triangles déroulés, deux vec4 par sommet (position, u ; normale, v)
@group(1) @binding(5) var<storage, read> mesh_v: array<vec4<f32>>;
// copie de la scène opaque : distorsion de chaleur
@group(2) @binding(0) var t_bd: texture_2d<f32>;
@group(2) @binding(1) var s_rep: sampler;
@group(2) @binding(2) var t_wdepth: __DEPTH_TYPE__;
struct FxView {
    inv_view_proj: mat4x4<f32>,
    // vent des particules (m/s)
    wind: vec4<f32>,
};
@group(2) @binding(3) var<uniform> fxv: FxView;

// image finale : luminosité réglée comprise
fn fx_out(c: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(c.rgb * g.quality.y, c.a);
}

// couleur (sans la luminosité réglée) et opacité du brouillard jusqu'à un point
fn fx_fog(wpos: vec3<f32>) -> vec4<f32> {
    let ray = wpos - g.cam_pos.xyz;
    let d = length(ray);
    return fog_terms(ray / max(d, 1e-4), d);
}

// ambiance reçue par une face tournée vers `n`
fn fx_ambient(n: vec3<f32>) -> vec3<f32> {
    if (g.env.x > 0.5) { return env_irradiance(env_dir(n)) * g.env.w; }
    return vec3<f32>(0.32 * g.flags.z);
}

fn fx_shadow(p: vec3<f32>, n: vec3<f32>) -> f32 {
    return char_shadow_at(p, n) * decor_shadow_at(p, n);
}

fn pcg(x: u32) -> u32 {
    let s = x * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}
fn rnd(s: ptr<function, u32>) -> f32 {
    *s = pcg(*s);
    return f32(*s >> 8u) / 16777216.0;
}

// courbe du jeu (début → milieu → fin) sur son domaine
fn curve(s: vec4<f32>, m: vec4<f32>, e: vec4<f32>, d0: f32, d1: f32, x: f32) -> vec4<f32> {
    let t = clamp((x - d0) / max(d1 - d0, 1e-4), 0.0, 1.0);
    if (t < 0.5) { return mix(s, m, t * 2.0); }
    return mix(m, e, t * 2.0 - 1.0);
}

// rotation de `v` autour de l'axe unitaire `a` (angle `ang`)
fn rot_axis(v: vec3<f32>, a: vec3<f32>, ang: f32) -> vec3<f32> {
    let c = cos(ang);
    let s = sin(ang);
    return v * c + cross(a, v) * s + a * dot(a, v) * (1.0 - c);
}

// repère de l'émetteur → repère de l'objet (rotation `Direction` × échelle)
fn em_dir(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(dot(em.rot0.xyz, v), dot(em.rot1.xyz, v), dot(em.rot2.xyz, v));
}

struct FOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) wpos: vec3<f32>,
    @location(2) color: vec4<f32>,
    // faisceau : coordonnées du masque (le long du ruban, en travers)
    @location(3) uv2: vec2<f32>,
    // particule-maillage : normale (monde)
    @location(4) nrm: vec3<f32>,
    // fondu contre le décor : largeur (m, 0 : aucun)
    @location(5) sw: f32,
    // ruban d'un `.fxd` : repère (direction du ruban vers sa queue, côté), image suivante
    // (coordonnées, part dans le mélange)
    @location(6) tan: vec3<f32>,
    @location(7) side: vec3<f32>,
    @location(8) uv3: vec3<f32>,
};

// tirages propres à une particule pour les forces des `.fxd` : accélération, rotation, phase,
// amplitude et fréquence de la turbulence
struct PRnd {
    ar: vec3<f32>,
    w: vec3<f32>,
    tph: vec3<f32>,
    tamp: f32,
    tfreq: f32,
    // agitation par axe (204) : phase, amplitude, fréquence
    wph: vec3<f32>,
    wamp: vec3<f32>,
    wfreq: vec3<f32>,
};

// Termes des `.fxd` dans le repère du monde, ajoutés après celui de l'objet : accélération
// (gravité…) et vent des particules (la vitesse tend vers lui au taux `f_wind.w`).
fn world_term(t: f32) -> vec3<f32> {
    var d = 0.5 * em.f_wacc.xyz * t * t;
    let k = em.f_wind.w;
    if (k > 1e-4) { d += fxv.wind.xyz * (t - (1.0 - exp(-k * t)) / k); }
    return d;
}

// déplacement d'une vitesse sinusoïdale d'amplitude `a`, de pulsation `om`, de phase `ph`
// (pulsation nulle : vitesse constante a · cos ph)
fn wobble(a: vec3<f32>, om: vec3<f32>, ph: vec3<f32>, t: f32) -> vec3<f32> {
    let safe = max(om, vec3<f32>(1e-3));
    let osc = a / safe * (sin(om * t + ph) - sin(ph));
    let lin = a * t * cos(ph);
    return select(osc, lin, om < vec3<f32>(1e-3));
}

// Mouvement d'une particule (repère de l'objet) à l'âge `t` (s) : naissance `p0`, vitesse `v0`,
// accélération, traînée, `OffsetCurve`, orbite (`orb` : rayon, fréquence, phase, active ;
// axe `oa`, départ `ob`) et rotation de l'instance au temps absolu `ta`.
fn motion(p0: vec3<f32>, v0: vec3<f32>, t: f32, life: f32, orb: vec4<f32>, oa: vec3<f32>, ob: vec3<f32>, ta: f32, pr: PRnd) -> vec3<f32> {
    let drag = em.vel2.z;
    var tv = t;
    if (drag > 1e-4) { tv = (1.0 - exp(-drag * t)) / drag; }
    // `.fxd`, traînée quadratique (200) : avec la linéaire k1, p = ln(1 + k2·|v0|·L(t)) / (k2·|v0|)
    // le long de v0, L(t) = (1 − e^(−k1 t)) / k1
    let k2 = em.f_misc.z;
    let sp0 = length(v0);
    if (k2 > 1e-5 && sp0 > 1e-4) { tv = log(1.0 + k2 * sp0 * tv) / (k2 * sp0); }
    var dp = v0 * tv + 0.5 * (em.acc.xyz + pr.ar) * t * t;
    // `.fxd`, forces (approchées sans pas de temps) : vitesse maximale
    if (em.f_acc_r.w > 0.0) {
        let lim = em.f_acc_r.w * t;
        let l = length(dp);
        if (l > lim) { dp *= lim / l; }
    }
    var p = p0 + dp;
    // attracteur : accélération vers le centre (atténuée sur le rayon), sans le dépasser
    if (em.f_attr2.w > 0.5) {
        let to = em.f_attr.xyz - p0;
        let dist = length(to);
        let r = max(em.f_attr2.x, 1e-3);
        if (dist < r && dist > 1e-4) {
            let fo = mix(em.f_attr2.y, em.f_attr2.z, dist / r);
            let sa = min(0.5 * em.f_attr.w * fo * t * t, dist);
            p += to / dist * sa;
        }
    }
    // tourbillon : rotation autour de l'axe (vitesse tangentielle) et aspiration vers lui
    if (em.f_vort2.w > 0.5) {
        let ax = em.f_vort2.xyz;
        let rel = p - em.f_vort.xyz;
        let hgt = dot(rel, ax);
        let rv = rel - ax * hgt;
        let rho = length(rv);
        let r = max(em.f_vort.w, 1e-3);
        if (rho < r && rho > 1e-4) {
            let fo = mix(em.f_vort3.z, em.f_vort3.w, rho / r);
            let rho1 = max(rho - em.f_vort3.y * fo * t, min(rho, 0.02 * r));
            let th = em.f_vort3.x * fo * t / max(0.5 * (rho + rho1), 0.05 * r);
            p = em.f_vort.xyz + ax * hgt + rot_axis(rv / rho * rho1, ax, th);
        }
    }
    // rotation autour de l'origine du système
    if (em.f_ang.w > 0.5) {
        let w = em.f_ang.xyz + pr.w;
        let wl = length(w);
        if (wl > 1e-5) { p = em.f_ang_c.xyz + rot_axis(p - em.f_ang_c.xyz, w / wl, wl * t); }
    }
    // turbulence : vitesse sinusoïdale par axe (phase au hasard), sauf le long de l'axe épargné
    if (em.f_turb.w > 0.5) {
        let om = 6.2831853 * max(pr.tfreq, 0.01);
        var dsp = pr.tamp / max(om, 0.5) * (sin(om * t + pr.tph) - sin(pr.tph));
        dsp -= em.f_turb.xyz * dot(dsp, em.f_turb.xyz) * em.f_misc.w;
        p += dsp;
    }
    // agitation par axe (204)
    if (em.f_wob.w > 0.5) {
        p += wobble(pr.wamp, 6.2831853 * pr.wfreq, pr.wph, t);
    }
    // collision : plan (rebond : part de la profondeur renvoyée) ou sphère (repoussé au bord)
    let ck = i32(em.f_col2.x + 0.5);
    if (ck == 1) {
        let dd = dot(p, em.f_col.xyz) - em.f_col.w;
        if (dd < 0.0) { p -= em.f_col.xyz * dd * (1.0 + em.f_col2.y); }
    } else if (ck == 2) {
        let rel = p - em.f_col.xyz;
        let l = length(rel);
        if (l < em.f_col.w && l > 1e-4) { p = em.f_col.xyz + rel / l * em.f_col.w; }
    }
    if (em.off_s.w > 0.5) {
        p += curve(vec4<f32>(em.off_s.xyz, 0.0), em.off_m, em.off_e, 0.0, 1.0, t / life).xyz;
    }
    if (orb.w > 0.5) {
        p += rot_axis(ob, oa, orb.z + orb.y * t) * orb.x;
    }
    if (abs(em.inst_spin.w) > 1e-5) {
        let ax = normalize(em.inst_spin.xyz + vec3<f32>(0.0, 0.0, 1e-6));
        p = rot_axis(p, ax, em.inst_spin.w * ta);
    }
    return em.pos.xyz + em_dir(p);
}

// pas de temps du jeu pour l'étirement des traînées (`g_secondsDelta`, une image à 60 i/s)
const STREAK_DT: f32 = 0.0166667;

// coordonnées `uv` (0..1 dans une image) dans l'image `f` d'une grille de `frames` images
// (colonnes `fx2.z` ; 0 : une colonne)
fn cell_uv(uv: vec2<f32>, f: f32, frames: f32) -> vec2<f32> {
    let cols = max(em.fx2.z, 1.0);
    let rows = max(ceil(frames / cols), 1.0);
    let fy = floor(f / cols);
    return (uv + vec2<f32>(f - fy * cols, fy)) / vec2<f32>(cols, rows);
}

@vertex
fn vs_fx(@builtin(vertex_index) vi: u32, @builtin(instance_index) inst: u32) -> FOut {
    var o: FOut;
    o.clip = vec4<f32>(0.0, 0.0, -1.0, 1.0);
    o.uv = vec2<f32>(0.0);
    o.wpos = vec3<f32>(0.0);
    o.color = vec4<f32>(0.0);
    o.uv2 = vec2<f32>(0.0);
    o.nrm = vec3<f32>(0.0, 1.0, 0.0);
    o.sw = em.f_misc.x;
    o.tan = vec3<f32>(1.0, 0.0, 0.0);
    o.side = vec3<f32>(0.0, 0.0, 1.0);
    o.uv3 = vec3<f32>(0.0);

    let per = max(u32(em.life.w), 1u);
    let raw = anchors[inst / per];
    var m = mat4x4<f32>(vec4<f32>(raw[0].xyz, 0.0), vec4<f32>(raw[1].xyz, 0.0), vec4<f32>(raw[2].xyz, 0.0), vec4<f32>(raw[3].xyz, 1.0));
    // effet joué une seule fois (tir, voir `fx::once`) : `raw[1].w` son âge (s), `raw[2].w` la
    // durée pendant laquelle il émet (0 : effet du décor, qui boucle), `raw[3].w` sa vitesse le
    // long de son axe Z (projectile)
    let single = raw[2].w > 0.0;
    let now = select(g.quality2.w, raw[1].w, single);
    let k = inst % per;
    let seed = u32(max(raw[0].w, 0.0));
    var s0 = pcg(seed ^ pcg(k * 2654435761u + 1u));
    let life = max(mix(em.life.x, em.life.y, rnd(&s0)), 0.01);
    let tt = max(now, 0.0) / life + rnd(&s0);
    var cycle = u32(floor(tt));
    var age = fract(tt);
    var t = age * life;
    if (single) {
        // débit d'un `.fxd` (2) : sans arrêt pour un effet qui dure sur place (champ d'une grenade)
        let lasting = raw[2].w > life && raw[3].w <= 0.0;
        if (em.once.y > 0.5 && (em.once.y < 1.5 || lasting)) {
            // émission continue pendant la durée de l'effet
            let span = select(raw[2].w, min(raw[2].w, em.once.z), em.once.z > 0.0);
            let birth = now - t;
            if (birth < 0.0 || birth > span) { return o; }
        } else {
            // toutes ses particules une seule fois, étalées sur `TimeDistribution` vies
            t = now - f32(k) / f32(per) * em.once.x * life;
            if (t < 0.0 || t >= life) { return o; }
            age = t / life;
            cycle = 0u;
        }
        // projectile : la particule suit l'effet, ou reste où elle est née
        // (arrivé au but, au bout de `raw[2].w`, il ne va pas plus loin)
        let far = raw[3].w * min(select(now, now - t, em.once.w > 0.5), raw[2].w);
        m[3] = vec4<f32>(raw[3].xyz + normalize(raw[2].xyz) * far, 1.0);
    }
    var s = pcg(s0 ^ (cycle * 2246822519u));
    // `.fxd`, déclencheur `BRTD` : salves de `fx3.z` s relancées tous les `fx3.x` à `fx3.y` s ;
    // seules se voient les particules nées pendant une salve (fenêtre n : début tiré au hasard
    // dans [n·max, n·max + max − min], par objet)
    if (em.fx3.w > 0.5 && !single) {
        let birth = g.quality2.w - t;
        let per_b = max(em.fx3.y, 0.01);
        let n = floor(birth / per_b);
        var sb = pcg(seed ^ pcg(bitcast<u32>(i32(n)) + 7u));
        let st = n * per_b + rnd(&sb) * max(em.fx3.y - em.fx3.x, 0.0);
        if (birth < st || birth >= st + em.fx3.z) { return o; }
    }

    // naissance dans la forme (repère de l'émetteur)
    let ty = i32(em.shape.x + 0.5);
    var p = vec3<f32>(0.0);
    var launch = vec3<f32>(0.0, 0.0, 1.0);
    let steps = em.shape.w;
    if (ty == 0) {
        p = mix(em.smin.xyz, em.smax.xyz, vec3<f32>(rnd(&s), rnd(&s), rnd(&s)));
        launch = vec3<f32>(0.0, 0.0, 1.0);
    } else if (ty == 1) {
        let z = rnd(&s) * 2.0 - 1.0;
        let a = rnd(&s) * 6.2831853;
        let d = vec3<f32>(sqrt(1.0 - z * z) * cos(a), sqrt(1.0 - z * z) * sin(a), z);
        p = d * mix(em.shape.z, em.shape.y, pow(rnd(&s), 0.3333));
        // `.fxd` : ellipsoïde (échelle par axe dans `smax`)
        if (em.fx2.w > 0.5 && dot(em.smax.xyz, em.smax.xyz) > 0.0) { p *= em.smax.xyz; }
        launch = d;
    } else if (ty == 2 || ty == 3) {
        var a = rnd(&s) * 6.2831853;
        if (steps > 0.5) { a = floor(rnd(&s) * steps) / steps * 6.2831853; }
        let d = vec3<f32>(cos(a), sin(a), 0.0);
        p = d * mix(em.shape.z, em.shape.y, sqrt(rnd(&s)));
        if (ty == 3) { p.z = rnd(&s) * em.smax.x; }
        launch = vec3<f32>(0.0, 0.0, 1.0) * cos(em.smax.w) + d * sin(em.smax.w);
    } else {
        var u = rnd(&s);
        if (steps > 0.5) { u = floor(rnd(&s) * (steps + 1.0)) / max(steps, 1.0); }
        p = mix(em.smin.xyz, em.smax.xyz, u);
        launch = vec3<f32>(0.0, 0.0, 1.0);
    }
    p += launch * em.smin.w;

    // vitesse
    let speed = mix(em.vel.w, em.vel2.x, rnd(&s));
    var dir = vec3<f32>(0.0);
    if (em.vel2.y > 0.5) {
        let z = rnd(&s) * 2.0 - 1.0;
        let a = rnd(&s) * 6.2831853;
        dir = vec3<f32>(sqrt(1.0 - z * z) * cos(a), sqrt(1.0 - z * z) * sin(a), z);
    } else if (em.vel2.w > 0.5) {
        dir = launch;
    }
    // `.fxd` : cône autour de Z (angle de base + part au hasard)
    if (em.fx2.w > 0.5) {
        let th = em.fx2.x + rnd(&s) * em.fx2.y;
        let az = rnd(&s) * 6.2831853;
        dir = vec3<f32>(sin(th) * cos(az), sin(th) * sin(az), cos(th));
    }
    let v0 = em.vel.xyz + dir * speed;
    // tirages des forces `.fxd` (suite à part : les autres tirages ne changent pas)
    var sr = pcg(s ^ 0x9e3779b9u);
    var pr: PRnd;
    pr.ar = (vec3<f32>(rnd(&sr), rnd(&sr), rnd(&sr)) * 2.0 - 1.0) * em.f_acc_r.xyz;
    pr.w = (vec3<f32>(rnd(&sr), rnd(&sr), rnd(&sr)) * 2.0 - 1.0) * em.f_ang_r.xyz;
    pr.tph = vec3<f32>(rnd(&sr), rnd(&sr), rnd(&sr)) * 6.2831853;
    pr.tamp = em.f_turb2.x + rnd(&sr) * em.f_turb2.y;
    pr.tfreq = em.f_turb2.z + rnd(&sr) * em.f_turb2.w;
    pr.wph = vec3<f32>(rnd(&sr), rnd(&sr), rnd(&sr)) * 6.2831853;
    pr.wamp = em.f_wob.xyz + vec3<f32>(rnd(&sr), rnd(&sr), rnd(&sr)) * em.f_wob2.xyz;
    pr.wfreq = em.f_wob3.xyz + vec3<f32>(rnd(&sr), rnd(&sr), rnd(&sr)) * em.f_wob4.xyz;

    // orbite
    var orb = vec4<f32>(0.0);
    var oa = vec3<f32>(0.0, 0.0, 1.0);
    var ob = vec3<f32>(1.0, 0.0, 0.0);
    if (em.orbit_axis.w > 0.5) {
        oa = normalize(em.orbit_axis.xyz);
        var b = cross(oa, vec3<f32>(0.0, 0.0, 1.0));
        if (length(b) < 1e-3) { b = cross(oa, vec3<f32>(1.0, 0.0, 0.0)); }
        ob = normalize(b);
        let r = mix(em.orbit.x, em.orbit.y, rnd(&s));
        let w = mix(em.orbit.z, em.orbit.w, rnd(&s));
        let ph = rnd(&s) * 6.2831853;
        orb = vec4<f32>(r, w, ph, 1.0);
    }

    // repère de l'objet, puis du monde
    let q = (m * vec4<f32>(motion(p, v0, t, life, orb, oa, ob, now, pr), 1.0)).xyz + world_term(t);
    let scale = length(m[0].xyz);

    let cam = g.cam_pos.xyz;
    let dist = length(q - cam);
    if (dist > em.grow.w * max(scale, 1.0)) { return o; }

    // couleur (plage, puis courbes)
    var col = mix(em.col_min, em.col_max, rnd(&s));
    if (em.c0d.z > 0.5) {
        var cv = curve(em.c0s, em.c0m, em.c0e, em.c0d.x, em.c0d.y, age);
        if (em.c1d.z > 0.5 && age >= em.c0d.y) {
            cv = curve(em.c1s, em.c1m, em.c1e, em.c1d.x, em.c1d.y, age);
        }
        col = col * cv;
    }
    let kind = i32(em.kind.x + 0.5);
    // traînées et faisceaux : couleur des sommets en gamma 2.2 (`streakParticle`, `beamParticle`)
    if (kind > 0) {
        col = vec4<f32>(pow(clamp(col.rgb, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2)), col.a);
    }
    // taille : plage × courbe × échelle ; grossissement avec la distance (`Scaler`)
    let sz_k = curve(vec4<f32>(em.size.z), vec4<f32>(em.size.w), vec4<f32>(em.size2.x), em.size2.y, em.size2.z, age).x;
    let gr = mix(1.0, em.grow.x, clamp((dist - em.grow.y) / max(em.grow.z - em.grow.y, 1e-3), 0.0, 1.0));
    var h = mix(em.size.x, em.size.y, rnd(&s)) * 0.5 * sz_k * em.pos.w * scale * gr;
    // angle et rotation
    var rate = mix(em.spin.z, em.spin.w, rnd(&s));
    if (em.size2.w > 0.5 && rnd(&s) > 0.5) { rate = -rate; }
    let ang = mix(em.spin.x, em.spin.y, rnd(&s)) + rate * t;
    let frame_r = rnd(&s);

    // image de la bande
    let frames = max(em.life.z, 1.0);
    var fr = em.frame.y;
    if (em.frame.x > 0.5 && em.frame.x < 1.5) { fr = floor(frame_r * frames); }
    if (em.frame.x > 1.5 && em.frame.x < 2.5) { fr = floor(mix(em.frame.z, em.frame.w, age)) % frames; }
    // `.fxd` : images jouées à la cadence `f_misc.y` (images/s) depuis la naissance
    if (em.frame.x > 2.5) { fr = floor(em.frame.y + t * em.f_misc.y) % frames; }
    fr = clamp(fr, 0.0, frames - 1.0);

    // ---- faisceau : ruban le long du chemin de la particule depuis sa naissance ----
    if (kind == 2) {
        let segs = max(em.kind.z, 1.0);
        let seg = f32(vi / 6u);
        var quad = array<vec2<f32>, 6>(
            vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
            vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0),
        );
        let cq = quad[vi % 6u];
        let sj = (seg + cq.x) / segs;
        let t0 = max(t - em.kind.w * life, 0.0);
        let tj = mix(t0, t, sj);
        let tja = now - (t - tj);
        let eps = max((t - t0) / segs, 1e-3) * 0.5;
        let qa = (m * vec4<f32>(motion(p, v0, max(tj - eps, 0.0), life, orb, oa, ob, tja, pr), 1.0)).xyz + world_term(max(tj - eps, 0.0));
        let qj = (m * vec4<f32>(motion(p, v0, tj, life, orb, oa, ob, tja, pr), 1.0)).xyz + world_term(tj);
        let qb = (m * vec4<f32>(motion(p, v0, tj + eps, life, orb, oa, ob, tja, pr), 1.0)).xyz + world_term(tj + eps);
        var tan = qb - qa;
        if (length(tan) < 1e-6) { tan = (m * vec4<f32>(em_dir(vec3<f32>(0.0, 0.0, 1.0)), 0.0)).xyz; }
        tan = normalize(tan);
        let eye = normalize(cam - qj + vec3<f32>(0.0, 1e-4, 0.0));
        var side = cross(eye, tan);
        if (length(side) < 1e-5) { side = cross(vec3<f32>(0.0, 1.0, 0.0), tan); }
        side = normalize(side);
        // largeur au moins ~2,5 pixels ; plus mince, le faisceau pâlit (comme le jeu)
        let cj = g.view_proj * vec4<f32>(qj, 1.0);
        if (cj.w <= 0.05) { return o; }
        let cs = g.view_proj * vec4<f32>(qj + side, 1.0);
        let px_m = length((cs.xy / max(cs.w, 1e-3) - cj.xy / cj.w) * g.screen.xy * 0.5);
        let w = max(h * 2.0, 2.5 / max(px_m, 1e-4));
        var kb = (h * 2.0) / w;
        // `HideFlatness` : vu dans l'axe, le faisceau s'efface (carré du cosinus, comme le shader)
        let fl = dot(tan, eye);
        kb *= 1.0 - clamp(em.beam.z, 0.0, 1.0) * fl * fl;
        // ruban d'un `.fxd` (`TrailParticleEmitter`) : fondu contre le décor sur `f_misc.x`
        // demi-largeurs ; près de la caméra, transparent jusqu'à `trail.y` m, opaque dès `trail.z`
        if (em.fx2.w > 0.5) {
            o.sw = em.f_misc.x * h;
            if (em.trail.z > em.trail.y) {
                kb *= clamp((cj.w - em.trail.y) / (em.trail.z - em.trail.y), 0.0, 1.0);
            }
        }
        // `beamParticle` éclairé : fondu contre le décor sur demi-largeur × `Softness`
        if (em.xml.w > 0.5 && em.light.y > 0.5) { o.sw = em.xml.x * w * 0.5; }
        var a = col.a * kb;
        // `.fxd` : couleur prémultipliée (alpha nul : purement additive)
        let pmb = em.fx2.w > 0.5;
        if (pmb) {
            col = col * kb;
            a = max(max(col.r, col.g), max(col.b, col.a));
        }
        if (a <= 0.0002) { return o; }
        let wp = qj + side * ((cq.y * 2.0 - 1.0) * w * 0.5);
        o.clip = g.view_proj * vec4<f32>(wp, 1.0);
        let ut = vec2<f32>(sj * em.beam.y + fract(now * em.beam.x), cq.y);
        o.uv = cell_uv(ut, fr, frames);
        o.uv2 = vec2<f32>(sj, cq.y);
        o.tan = -tan;
        o.side = side;
        // `TrailParticleEmitter`, bit 2 : fondu vers l'image suivante
        if ((u32(em.trail.x) & 4u) != 0u && em.frame.x > 2.5) {
            let fv = em.frame.y + t * em.f_misc.y;
            o.uv3 = vec3<f32>(cell_uv(ut, (floor(fv) + 1.0) % frames, frames), fract(fv));
        }
        o.wpos = qj;
        o.color = vec4<f32>(col.rgb, a);
        if (pmb) { o.color = col; }
        return o;
    }

    // ---- particule-maillage (`.fxd`, module 102) : triangles du `.dme` tournés autour d'un axe
    // tiré au hasard (angle et vitesse de rotation du module 201), à l'échelle de la taille ----
    if (kind == 3) {
        let nv = arrayLength(&mesh_v) / 2u;
        if (nv < 3u || vi >= nv) { return o; }
        let a0 = mesh_v[vi * 2u];
        let a1 = mesh_v[vi * 2u + 1u];
        var sx = pcg(s ^ 0x85ebca6bu);
        let rz = rnd(&sx) * 2.0 - 1.0;
        let raz = rnd(&sx) * 6.2831853;
        let rax = vec3<f32>(sqrt(1.0 - rz * rz) * cos(raz), sqrt(1.0 - rz * rz) * sin(raz), rz);
        var lp = rot_axis(a0.xyz, rax, ang) * h;
        var ln = rot_axis(a1.xyz, rax, ang);
        // `.fxd`, rotation sur les trois axes (201) : angle de départ et vitesse tirés par axe
        if (em.f_rot.w > 0.5) {
            let e = mix(em.f_rot.xyz, em.f_rot2.xyz, vec3<f32>(rnd(&sx), rnd(&sx), rnd(&sx)))
                + mix(em.f_rot3.xyz, em.f_rot4.xyz, vec3<f32>(rnd(&sx), rnd(&sx), rnd(&sx))) * t;
            lp = rot_axis(rot_axis(rot_axis(a0.xyz, vec3<f32>(1.0, 0.0, 0.0), e.x), vec3<f32>(0.0, 1.0, 0.0), e.y), vec3<f32>(0.0, 0.0, 1.0), e.z) * h;
            ln = rot_axis(rot_axis(rot_axis(a1.xyz, vec3<f32>(1.0, 0.0, 0.0), e.x), vec3<f32>(0.0, 1.0, 0.0), e.y), vec3<f32>(0.0, 0.0, 1.0), e.z);
        }
        let wp = q + (m * vec4<f32>(lp, 0.0)).xyz / max(scale, 1e-4);
        o.clip = g.view_proj * vec4<f32>(wp, 1.0);
        o.uv = vec2<f32>(a0.w, a1.w);
        o.wpos = wp;
        o.color = vec4<f32>(col.rgb, 1.0);
        o.nrm = normalize((m * vec4<f32>(ln, 0.0)).xyz + vec3<f32>(0.0, 1e-6, 0.0));
        return o;
    }

    // orientation : face à la caméra, ou tournée selon `FacingDirection`
    var nrm = (cam - q) / max(dist, 1e-3);
    if (em.facing.w < 0.5) {
        nrm = normalize((m * vec4<f32>(em_dir(em.facing.xyz), 0.0)).xyz);
    }
    var right = cross(vec3<f32>(0.0, 1.0, 0.0), nrm);
    if (length(right) < 1e-3) { right = vec3<f32>(1.0, 0.0, 0.0); }
    right = normalize(right);
    var up = cross(nrm, right);
    // vitesse dans le monde (traînées, sprites « lollipop ») : repère du jeu, `up` le long de la
    // vitesse vue de face, `right` en travers
    var stretch = 1.0;
    if (kind == 1 || em.beam.w > 0.5) {
        let dtv = 0.02;
        let qp = (m * vec4<f32>(motion(p, v0, max(t - dtv, 0.0), life, orb, oa, ob, now - dtv, pr), 1.0)).xyz + world_term(max(t - dtv, 0.0));
        let vel = (q - qp) / dtv;
        let pv = q - cam;
        let r1 = cross(vel, pv);
        if (length(r1) > 1e-5 * length(pv)) {
            right = normalize(r1);
            up = normalize(cross(pv, right));
            if (kind == 1) {
                stretch = max(1.0, 2.0 * STREAK_DT * em.kind.y * dot(vel, up) / max(h, 1e-4));
            }
        }
    }
    let ax = right * cos(ang) + up * sin(ang);
    let ay = up * cos(ang) - right * sin(ang);

    // un sprite plus petit qu'un pixel scintillerait : on le grossit en baissant son opacité
    let c0 = g.view_proj * vec4<f32>(q, 1.0);
    if (c0.w <= 0.05) { return o; }
    let c1 = g.view_proj * vec4<f32>(q + ax * h, 1.0);
    let px = length((c1.xy / max(c1.w, 1e-3) - c0.xy / c0.w) * g.screen.xy * 0.5);
    var a = col.a;
    // `.xml` (`SpriteParticle`, `streakParticle`) : fondu sur demi-taille × `Softness` ;
    // `HideFlatness` : un sprite à orientation fixe vu par la tranche s'efface
    // (1 + HideFlatness · (cos² − 1), cosinus entre sa normale et la visée)
    let h0 = h;
    if (em.xml.w > 0.5 && kind <= 1) {
        o.sw = h0 * em.xml.x;
        if (kind == 0 && em.facing.w < 0.5 && em.beam.z > 0.0) {
            let cf = dot(nrm, normalize(q - cam));
            a *= max(1.0 + em.beam.z * (cf * cf - 1.0), 0.0);
        }
    }
    // `.fxd` : couleur prémultipliée (alpha nul : purement additive)
    let pm = em.fx2.w > 0.5 && em.light.y < 0.5 && kind == 0;
    if (pm) { a = max(max(col.r, col.g), max(col.b, col.a)); }
    if (px < 0.7) {
        let kk = 0.7 / max(px, 1e-3);
        h *= kk;
        a /= kk * kk;
        if (pm) { col = col / (kk * kk); }
    }
    if (a <= 0.001) { return o; }

    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let c = corners[vi % 6u];
    var wp = q + ax * (c.x * h) + ay * (c.y * h);
    // `.fxd` : rapport largeur / hauteur, décalage dans le plan (en demi-tailles, la largeur
    // comprise) et avancée vers la caméra
    if (em.sp_asp.w > 0.5 && kind == 0 && em.facing.w < 1.5) {
        let asp = curve(vec4<f32>(em.sp_asp.x), vec4<f32>(em.sp_asp.y), vec4<f32>(em.sp_asp.z), 0.0, 1.0, age).x;
        var off = vec2<f32>(0.0);
        if (em.sp_ox.w > 0.5) {
            off = vec2<f32>(curve(vec4<f32>(em.sp_ox.x), vec4<f32>(em.sp_ox.y), vec4<f32>(em.sp_ox.z), 0.0, 1.0, age).x,
                curve(vec4<f32>(em.sp_oy.x), vec4<f32>(em.sp_oy.y), vec4<f32>(em.sp_oy.z), 0.0, 1.0, age).x);
        }
        let toc = normalize(cam - q);
        wp = q + ax * ((c.x + off.x) * asp * h) + ay * ((c.y + off.y) * h) + toc * (em.sp_oy.w * h);
    }
    if (kind == 1) {
        // traînée : le coin tourné, puis étiré le long de la vitesse
        let ex = c.x * cos(ang) - c.y * sin(ang);
        let ey = c.x * sin(ang) + c.y * cos(ang);
        wp = q + right * (ex * h) + up * (ey * h * stretch);
    }
    // `.fxd`, orientation 4 : tourné autour de l'axe de lancement, étiré le long de lui
    // (× `kind.y`) ; la texture court le long de l'axe (u), comme celle d'un faisceau
    if (em.facing.w > 1.5) {
        let axis = normalize((m * vec4<f32>(em_dir(em.facing.xyz), 0.0)).xyz + vec3<f32>(0.0, 1e-6, 0.0));
        var side = cross(axis, cam - q);
        if (length(side) < 1e-5) { side = cross(axis, vec3<f32>(1.0, 0.0, 0.0)); }
        side = normalize(side);
        wp = q + axis * (c.x * h * max(em.kind.y, 0.01)) + side * (c.y * h);
    }
    // `.xml` : `DepthBias` : le sprite est rapproché de la caméra (vers l'œil, de demi-taille ×
    // DepthBias à sa profondeur), comme le vertex shader `SpriteParticle` du jeu
    if (em.xml.w > 0.5 && kind == 0 && em.xml.y != 0.0) {
        let dd = max(c0.w + h0, 0.1);
        wp = cam + (wp - cam) * max(1.0 - h0 * em.xml.y / dd, 0.0);
    }
    o.clip = g.view_proj * vec4<f32>(wp, 1.0);
    o.uv = vec2<f32>((fr + c.x * 0.5 + 0.5) / frames, 0.5 - c.y * 0.5);
    // `.fxd` : images en grille (colonnes dans `fx2.z`)
    if (em.fx2.z > 0.5) {
        let cols = em.fx2.z;
        let rows = max(ceil(frames / cols), 1.0);
        let fc = fr - floor(fr / cols) * cols;
        let fy = floor(fr / cols);
        o.uv = vec2<f32>((fc + c.x * 0.5 + 0.5) / cols, (fy + 0.5 - c.y * 0.5) / rows);
    }
    o.wpos = q;
    o.color = vec4<f32>(col.rgb, min(a, 1.0));
    if (pm) { o.color = col; }
    return o;
}

// Shader `SpriteParticleEmitter` du jeu : couleur de la texture × couleur de la particule ; les
// particules non éclairées (`LitMode` 0) tirent leur forme et leur lumière de la `_cbt`
// (lumière 2^(8 g − 4), comme les lumières peintes), × 2^(`Brightness` − 8) ; les autres sont
// éclairées par le soleil (part `Scattering`) et le ciel. Image divisée par le point blanc.
// `streakParticle` : texture × couleur × 2^(`Brightness` − 8), ajoutée à l'image.
// `beamParticle` : texture × masque × couleur × opacité × 2^(8 g(bump) + `Brightness` − 11),
// mélangé par l'alpha (opacité × alpha de la texture et du masque).
// `.xml` : `BlackPoint` (shaders `SpriteParticle` et `streakParticle` du jeu) : l'opacité de la
// particule (alpha des sommets `va`) ne multiplie plus l'alpha de la texture `ta` mais en
// relève le seuil (érosion), mélangé à proportion de BlackPoint ; au-delà de 1,1 le sprite
// n'est plus multiplié par l'opacité avant l'érosion
fn erode(ta: f32, va: f32, streak: bool) -> f32 {
    let bp = em.xml.z;
    if (em.xml.w < 0.5 || bp <= 0.0) { return ta * va; }
    let v = clamp(va, 1e-4, 1.0);
    if (streak) { return clamp(mix(ta * va, (ta + va - 1.0) / v, bp), 0.0, 1.0); }
    var a = ta;
    if (bp < 1.1) { a = ta * va; }
    let e = clamp((a - (1.0 - v)) / v, 0.0, 1.0);
    return mix(a, e, clamp(bp, 0.0, 1.0));
}

// sRGB → linéaire (textures lues telles quelles, que le shader du jeu convertit lui-même)
fn srgb_decode(c: vec3<f32>) -> vec3<f32> {
    let k = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(k / 12.92, pow((k + 0.055) / 1.055, vec3<f32>(2.4)), k >= vec3<f32>(0.04045));
}

// fondu contre le décor (`.fxd` : `Softness`, m ; ruban `.fxd` : demi-largeur × `g_options.y` ;
// `.xml` : demi-taille × `Softness`) : la particule s'efface à l'approche de la surface opaque
// derrière elle (distances à la caméra du pixel de la scène et du fragment)
fn soft_k(i: FOut) -> f32 {
    let sw = i.sw;
    if (sw <= 0.0) { return 1.0; }
    let size = vec2<i32>(g.screen.xy);
    let px = clamp(vec2<i32>(i.clip.xy), vec2<i32>(0), size - vec2<i32>(1));
    let ds = textureLoad(t_wdepth, px, 0);
    if (ds <= 0.0) { return 1.0; }
    let ndc = vec2<f32>(i.clip.x / g.screen.x * 2.0 - 1.0, 1.0 - i.clip.y / g.screen.y * 2.0);
    let ws = fxv.inv_view_proj * vec4<f32>(ndc, ds, 1.0);
    let wf = fxv.inv_view_proj * vec4<f32>(ndc, i.clip.z, 1.0);
    let gap = distance(ws.xyz / ws.w, g.cam_pos.xyz) - distance(wf.xyz / wf.w, g.cam_pos.xyz);
    return clamp(gap / sw, 0.0, 1.0);
}

fn fx_color(i: FOut) -> vec4<f32> {
    let tc = textureSample(t_col, s_rep, i.uv);
    let tb = textureSample(t_bump, s_rep, i.uv);
    let tm = textureSample(t_mask, s_rep, i.uv2);
    let tc2 = textureSample(t_col, s_rep, i.uv3.xy);
    let kind = i32(em.kind.x + 0.5);
    // `.fxd` : distorsion de chaleur : la carte de normales décale l'image de la scène opaque
    // (lumière directe) derrière la particule, à proportion de son opacité
    if (em.fx4.x > 0.0) {
        let cov = clamp(max(max(i.color.r, i.color.g), max(i.color.b, i.color.a)) * tc.a, 0.0, 1.0);
        let nm = tc.rg * 2.0 - 1.0;
        let uv = clamp(i.clip.xy / max(g.screen.xy, vec2<f32>(1.0)) + nm * em.fx4.x * cov, vec2<f32>(0.001), vec2<f32>(0.999));
        let tsz = vec2<f32>(textureDimensions(t_bd));
        let bg = textureLoad(t_bd, vec2<i32>(clamp(uv * tsz, vec2<f32>(0.0), tsz - 1.0)), 0).rgb;
        return vec4<f32>(bg * cov, cov);
    }
    // `.fxd` : particule-maillage, éclairée par le soleil (ombres) et le ciel
    if (kind == 3 && em.fx4.z > 0.5) {
        // traçante (`GlowBlend1TextureTint`) : lueur ajoutée à l'image, sans éclairage
        let ft = fx_fog(i.wpos);
        return fx_out(vec4<f32>(tc.rgb * tc.a * i.color.rgb * exp2(em.light.x - 8.0) * FX_UNIT * (1.0 - ft.a), 0.0));
    }
    if (kind == 3) {
        if (tc.a < 0.35) { discard; }
        let n = normalize(i.nrm);
        let lit = fx_shadow(i.wpos, n);
        var c = tc.rgb * i.color.rgb * (fx_ambient(n) + g.sun.rgb * max(dot(n, normalize(-g.light_dir.xyz)), 0.0) * lit);
        let ft = fx_fog(i.wpos);
        c = mix(c, ft.rgb, ft.a);
        return fx_out(vec4<f32>(c, 1.0));
    }
    if (kind == 1) {
        let a = clamp(erode(tc.a, i.color.a, true), 0.0, 1.0) * soft_k(i);
        let rgb = tc.rgb * i.color.rgb * exp2(em.light.x - 8.0) * FX_UNIT;
        let ft = fx_fog(i.wpos);
        return fx_out(vec4<f32>(rgb * a * (1.0 - ft.a), 0.0));
    }
    if (kind == 2 && em.fx2.w > 0.5) {
        // ruban d'un `.fxd`, shader `TrailParticleEmitter` du jeu : texture (fondue vers l'image
        // suivante) × masque, tous deux en sRGB et prémultipliés par leur alpha, × couleur
        // prémultipliée × 2^(`Brightness` − 8)
        let pc = mix(vec4<f32>(tc.rgb * tc.a, tc.a), vec4<f32>(tc2.rgb * tc2.a, tc2.a), clamp(i.uv3.z, 0.0, 1.0));
        let pt = pc * vec4<f32>(srgb_decode(tm.rgb) * tm.a, tm.a);
        var rgb = pt.rgb * i.color.rgb * exp2(em.light.x - 8.0);
        let a = clamp(pt.a * i.color.a, 0.0, 1.0);
        // `g_whitePoint` du jeu (comme pour `beamParticle`)
        let wp = max(g.skyp.y, 1e-3);
        if (em.light.y > 0.5) {
            // éclairé (bit 3) : normale de la carte (dépliée deux fois, comme le jeu) dans le
            // repère du ruban ; soleil (ombres) enveloppé de `Scattering`, plus le ciel
            let nt = normalize(tb.rgb * 2.0 - 1.0) * 2.0 - 1.0;
            let tt = normalize(i.tan);
            let ss = normalize(i.side);
            let n = normalize(nt.x * tt + nt.y * ss - nt.z * cross(tt, ss));
            let sc = em.trail.w;
            let wrap = pow(max(dot(n, normalize(-g.light_dir.xyz)) + sc, 0.0) / (1.0 + sc), 1.0 + 3.0 * sc);
            rgb = rgb * (g.sun.rgb * fx_shadow(i.wpos, n) * wrap + fx_ambient(n)) / wp;
        } else {
            // non éclairé : divisé par mix(point blanc, 1, `Scattering`) (1 : tel quel)
            rgb = rgb * FX_UNIT / mix(wp, 1.0, clamp(em.trail.w, 0.0, 1.0));
        }
        let ft = fx_fog(i.wpos);
        return fx_out(vec4<f32>(rgb * (1.0 - ft.a) + ft.rgb * ft.a * a, a) * soft_k(i));
    }
    if (kind == 2 && em.light.y > 0.5) {
        // `beamParticle` éclairé (`LitMode` 1, sans relief : fumée d'une explosion, traînée
        // d'avion) : texture × masque × couleur, sous le quart du soleil et le ciel ; seul ce que
        // la couleur × 2^(`Brightness` − 8) a au-delà de 1 brille de lui-même. Le jeu multiplie
        // une seconde fois par la couleur sous `BlackPoint` 1,1
        let k = exp2(em.light.x - 8.0);
        let base = tc.rgb * tm.rgb * i.color.rgb;
        let up = vec3<f32>(0.0, 1.0, 0.0);
        let light = g.sun.rgb * fx_shadow(i.wpos, up) * 0.25 + fx_ambient(up);
        var rgb = base * (min(k, 1.0) * light + max(i.color.rgb * k - 1.0, vec3<f32>(0.0)) * FX_UNIT);
        if (em.xml.z < 1.1) { rgb = rgb * i.color.rgb; }
        let a = clamp(erode(tc.a * tm.a * soft_k(i), i.color.a, false), 0.0, 1.0);
        let ft = fx_fog(i.wpos);
        return fx_out(vec4<f32>(mix(rgb, ft.rgb, ft.a) * a, a));
    }
    if (kind == 2) {
        // `beamParticle` : couleur = texture × masque × couleur × gain / R(bump) × opacité ;
        // alpha = sat(gain / point blanc) × opacité × R(bump) × alpha de la texture et du masque ;
        // mélangé par alpha (la couleur porte déjà l'opacité, qui compte donc deux fois : les
        // ascenseurs, `white_square` en bump, gain 2^9,5, alpha 0,03, restent un voile léger)
        let gain = exp2(8.0 * tb.g + em.light.x - 11.0) * FX_UNIT;
        let op = i.color.a * tb.a;
        let br = max(tb.r, 0.0078125);
        let rgb = tc.rgb * tm.rgb * i.color.rgb * gain / br * op;
        let a = clamp(clamp(gain / max(g.skyp.y, 1e-4), 0.0, 1.0) * op * br * tc.a * tm.a, 0.0, 1.0);
        let ft = fx_fog(i.wpos);
        let k = a * (1.0 - ft.a);
        return fx_out(vec4<f32>(rgb * k, k));
    }
    var c = tc.rgb * i.color.rgb;
    var a = erode(tc.a, i.color.a, false);
    let gain = exp2(em.light.x - 8.0);
    // `.fxd` non éclairé : couleur prémultipliée (lumière ajoutée) ; l'alpha seul masque le fond
    if (em.fx2.w > 0.5 && em.light.y < 0.5) {
        var cov = tc.a;
        var lum = 1.0;
        var op = cov * i.color.a;
        if (em.light.w > 0.5) {
            var e = tb.g;
            if (e < 0.1875) {
                let q = (e - 0.1875) * 5.333333;
                e = 0.1875 - q * q;
            }
            cov = cov * tb.a;
            lum = exp2(e * 8.0 - 4.0);
            op = cov * i.color.a * tb.r;
        }
        let rgb = tc.rgb * i.color.rgb * cov * lum * gain * FX_UNIT;
        op = clamp(op, 0.0, 1.0);
        let ft = fx_fog(i.wpos);
        return fx_out(vec4<f32>(rgb * (1.0 - ft.a) + ft.rgb * ft.a * op, op) * soft_k(i));
    }
    if (em.light.y < 0.5) {
        if (em.light.w > 0.5) {
            // `_cbt` : R opacité, G lumière, A forme. La lumière s'ajoute (sortie prémultipliée), 
            // l'opacité seule masque ce qui est derrière (0 pour les lueurs : purement additives)
            var e = tb.g;
            if (e < 0.1875) {
                let q = (e - 0.1875) * 5.333333;
                e = 0.1875 - q * q;
            }
            let shape = erode(tc.a * tb.a, i.color.a, false);
            let rgb = c * shape * exp2(e * 8.0 - 4.0) * gain * FX_UNIT;
            let op = clamp(shape * tb.r, 0.0, 1.0);
            let ft = fx_fog(i.wpos);
            return fx_out(vec4<f32>(rgb * (1.0 - ft.a) + ft.rgb * ft.a * op, op) * soft_k(i));
        }
        c = c * gain * FX_UNIT;
    } else {
        let up = vec3<f32>(0.0, 1.0, 0.0);
        let lit = fx_shadow(i.wpos, up);
        let v = normalize(g.cam_pos.xyz - i.wpos);
        let amb = (fx_ambient(up) + fx_ambient(v)) * 0.5;
        c = c * (amb + g.sun.rgb * lit * mix(0.5, 1.0, clamp(em.light.z, 0.0, 1.0)));
    }
    a = clamp(a, 0.0, 1.0);
    let ft = fx_fog(i.wpos);
    c = mix(c, ft.rgb, ft.a);
    return fx_out(vec4<f32>(c * a, a) * soft_k(i));
}

// effets : translucides, sans ambiance à occulter (voir `SceneOut`)
@fragment
fn fs_fx(i: FOut) -> SceneOut {
    return scene_out(fx_color(i));
}
