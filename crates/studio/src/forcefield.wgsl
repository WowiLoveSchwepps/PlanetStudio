// Champs de force du jeu (dômes-boucliers des bases et des portails, portes IFF) : shaders
// `ForceFieldColor` et `ForceFieldColor_planar` (portes), d'après leur désassemblage et le portage de
// PlanetSideLocal. Ajouté au module des maillages (`SHADER`), avec la profondeur de l'image en plus.
//
// Deux couches de bruit 3D (`perlinNoise3D_Equalized`) lues à la position × `NoiseTiling`, chacune
// somme de deux lectures qui défilent ; `ff_ridge` garde la crête où leur moyenne vaut 0,5 : des
// filaments qui ondulent. Couche fine (temps × `NoiseSpeed`) : alpha = crête ^ 2^(9 (1 −
// `NoiseThickness`)), couleur (crête × `ShieldColor` × (`Hottness` + 1) / 2) ^ (`Hottness` + 1).
// Couche large (coordonnées / 4) : alpha = crête ^ 4,757 / 2, couleur crête × `ShieldColor` / 2. Le
// tout × le reflet rasant (bord vif vu de dehors ; vu de dedans, éteint vers `BackFaceFadeDis`),
// mêlé à la texture `Color` éventuelle, remplacé par la couche large au contact du décor, voilé par
// le brouillard, puis × 2^(8 alpha − 4) : une radiance, divisée par le point blanc. S'y ajoute
// `ForceFieldOpacity` × `ShieldColor`, directement en unités de l'image. Le jeu ajoute cette lumière
// au décor quand `ForceFieldAdditive` (`mat.detail.w`), sinon il le voile. Le décor vu à travers est
// déformé (`ff_distortion`). Non repris : l'atténuation du contact selon le plan lointain du jeu
// (inconnu).

@group(3) @binding(0) var t_fdepth: __DEPTH_TYPE__;
// copie de la scène dessinée avant l'eau ou les champs de force (sans anticrénelage), relue décalée
@group(3) @binding(1) var t_fscene: texture_2d<f32>;

// Écart de couleur quand on relit la scène décalée de `px` pixels (réfraction de l'eau, distorsion
// des champs de force) : à ajouter, × la part du décor qui reste visible, à ce qui est déjà
// dessiné. Le point décalé doit être derrière la surface (pas un objet devant elle), sinon rien.
fn screen_shift(clip: vec4<f32>, px: vec2<f32>) -> vec3<f32> {
    let res = vec2<f32>(textureDimensions(t_fscene));
    let here = clamp(clip.xy, vec2<f32>(0.5), res - 0.5);
    let q = clamp(here + px, vec2<f32>(0.5), res - 0.5);
    if (textureLoad(t_fdepth, vec2<i32>(q), 0) >= clip.z) { return vec3<f32>(0.0); }
    return textureSampleLevel(t_fscene, s_noise3, q / res, 0.0).rgb - textureSampleLevel(t_fscene, s_noise3, here / res, 0.0).rgb;
}

// Distorsion des champs de force (shaders `ForceFieldDistortion` et `_planar` du jeu, désassemblés) :
// `noise.dds` lue deux fois sur les UV, défilant de `NoiseSpeed` × (0, `DistortionSpeedV`) et ×
// (`DistortionSpeedU`, 0) par seconde : (a − 0,5) · `DistortionScaleV` + (b − 0,5) ·
// `DistortionScaleU`, éteint vers 100 m, écrit comme direction × sin(longueur · π / 2) ×
// `FadeModelMaterial` × le reflet rasant `f` (nul face à la caméra) dans le tampon de distorsion,
// relu comme pour l'eau (`water_refraction`) : × 2 × diagonale / 16 pixels. Rend le décalage en
// pixels.
fn ff_distortion(i: VOut, z: f32, f: f32) -> vec2<f32> {
    let k = mat.eco_layer[4];
    let ns = mat.eco_layer[0].x;
    let t = g.quality2.w;
    let a = textureSample(t_dsel, s_main, i.uv + vec2<f32>(0.0, ns * k.y * t)).rg;
    let b = textureSample(t_dsel, s_main, i.uv + vec2<f32>(ns * k.x * t, 0.0)).rg;
    let off = ((a - 0.5) * k.w + (b - 0.5) * k.z) * clamp((100.0 - z) * 0.01, 0.0, 1.0);
    let l = length(off);
    if (l <= 0.0) { return vec2<f32>(0.0); }
    let res = vec2<f32>(textureDimensions(t_fscene));
    return -off / l * sin(l * 1.5707963) * mat.eco_layer[2].x * f * (2.0 * length(res) / 16.0);
}

// (le jeu lit le bruit sans mips : niveau 0)
fn ff_ridge(a: vec3<f32>, b: vec3<f32>) -> f32 {
    let n = textureSampleLevel(t_noise3, s_noise3, a, 0.0).r + textureSampleLevel(t_noise3, s_noise3, b, 0.0).r;
    return 1.0 - clamp(abs(0.5 - 0.5 * n), 0.0, 1.0);
}

// distance de la caméra au décor derrière ce pixel : le rayon est le même que pour `wpos` (à la
// distance `z`), les distances y sont donc proportionnelles aux profondeurs de vue
fn ff_scene_dist(frag: vec2<f32>, wpos: vec3<f32>, z: f32) -> f32 {
    let d = textureLoad(t_fdepth, vec2<i32>(frag), 0);
    if (d <= 0.0) { return 1.0e6; }
    let m = transpose(g.view_proj);
    // profondeur écrite = a + b / w, w la profondeur de vue
    let a = dot(m[2].xyz, m[3].xyz) / max(dot(m[3].xyz, m[3].xyz), 1e-8);
    let b = m[2].w - a * m[3].w;
    let w_scene = b / max(d - a, 1e-9);
    let w_here = dot(m[3], vec4<f32>(wpos, 1.0));
    return z * w_scene / max(w_here, 1e-4);
}

// Shader `AdditiveGlow` du jeu : trois textures défilantes (`Color1..3` sur UV0, UV1, UV2), × `Tint`n
// × `Boost`n, chacune pesée par son alpha (défilement `AScroll`n), puis le fond `Background` ×
// `BackgroundBoost` selon `BackgroundAlpha`. La couleur s'ajoute ; l'alpha, part du décor voilée,
// s'annule à moins d'un mètre du décor derrière.
fn additive_glow(i: VOut) -> vec4<f32> {
    let t = g.quality2.w;
    let l = mat.eco_layer;
    let e = mat.eco_size;
    let c1 = textureSample(t_diffuse, s_main, i.uv + t * l[3].xy).rgb;
    let a1 = textureSample(t_diffuse, s_main, i.uv + t * l[4].zw).a;
    let c2 = textureSample(t_normal, s_main, i.uv1 + t * l[3].zw).rgb;
    let a2 = textureSample(t_normal, s_main, i.uv1 + t * e[0].xy).a;
    let c3 = textureSample(t_spec, s_main, i.uv2 + t * l[4].xy).rgb;
    let a3 = textureSample(t_spec, s_main, i.uv2 + t * e[0].zw).a;
    let rgb = c1 * l[0].rgb * l[0].w * a1 + c2 * l[1].rgb * l[1].w * a2 + c3 * l[2].rgb * l[2].w * a3;
    let alpha = clamp(a1 + a2 + a3, 0.0, 1.0);
    let ba = e[2].x;
    let bg = e[1].rgb * e[1].w * ba;
    let o = max(alpha * (rgb - bg) + bg, vec3<f32>(0.0)) * g.skyp.y * g.quality.y;
    let ce = apply_fog(o, i.wpos) - apply_fog(vec3<f32>(0.0), i.wpos);
    let z = distance(g.cam_pos.xyz, i.wpos);
    let gap = abs(ff_scene_dist(i.clip.xy, i.wpos, z) - z);
    return vec4<f32>(max(ce, vec3<f32>(0.0)), clamp(alpha + ba, 0.0, 1.0) * clamp(gap, 0.0, 1.0));
}

// Nappe de brouillard du jeu (shader `GroundFog`, décompilé ; modèle `Common_Props_Vol_Fog`) :
// - opacité : deux lectures du bruit 3D sur les UV (× `Scale` et × `DetailScale`, défilant de
//   `ScrollU`, `ScrollV` par seconde ; 3e coordonnée : y de `o` + défilements), leur
//   produit + `DepthImpact` × l'écart vertical (borné à 1 m) entre la nappe et le décor derrière ;
//   × le fondu au contact du décor (2 m de profondeur de vue) et près de l'œil (1 m) ; puis
//   ÷ `PeakAlphaFromTexture`, courbe 6x⁵ − 15x⁴ + 10x³, puissance `AlphaContrast` ;
// - couleur : la sonde du ciel au niveau 5 (sur 256 px ; 6 sur les 512 du studio) dans la
//   direction −`o`, sans éclairage ni brouillard de distance.
// `o` est la position du point dans le jeu, normalisée : le shader du jeu normalise sa position
// monde (absolue, comme le montre l'eau qui calcule `g_eyePos` − position), pas le regard. C'est
// donc la direction du centre de la carte vers le point : la couleur est celle du ciel près de
// l'horizon, du côté du centre de la carte, presque la même sur toute la nappe.
// Mélange du jeu SRCALPHA / INVSRCALPHA, ici en prémultiplié.
fn ground_fog(i: VOut) -> vec4<f32> {
    let k0 = mat.eco_layer[0];
    let k1 = mat.eco_layer[1];
    let t = g.quality2.w;
    let ray = i.wpos - g.cam_pos.xyz;
    let z = max(length(ray), 1e-4);
    let d = ray / z;
    // profondeurs de vue de la nappe et du décor derrière (même rayon)
    let m = transpose(g.view_proj);
    let w_here = dot(m[3], vec4<f32>(i.wpos, 1.0));
    let dist_scene = ff_scene_dist(i.clip.xy, i.wpos, z);
    let w_scene = w_here * dist_scene / z;
    let depth = min(abs(d.y * (dist_scene - z)), 1.0) * k0.x;
    // bruit
    let su = k0.y * t;
    let sv = k0.z * t;
    // position dans le jeu (décalage du décor, comme l'ombre des nuages ; relevée d'un mètre)
    let pg = i.wpos + g.cloud_so.xyz;
    let o = select(vec3<f32>(0.0, 1.0, 0.0), normalize(pg), dot(pg, pg) > 1e-6);
    let c = o.y + su + sv;
    let n1 = textureSample(t_noise3, s_noise3, vec3<f32>(i.uv.x * k0.w + su, c, i.uv.y * k0.w - sv)).r;
    let n2 = textureSample(t_noise3, s_noise3, vec3<f32>(i.uv.x * k1.x + su, c, i.uv.y * k1.x - sv)).r;
    let soft = clamp(clamp(w_here, 0.0, 1.0) + (w_scene - w_here) * 0.5, 0.0, 1.0);
    let x = clamp(clamp(n1 * n2 + depth, 0.0, 1.0) * soft / k1.y, 0.0, 1.0);
    let s5 = x * x * x * (x * (x * 6.0 - 15.0) + 10.0);
    let a = select(0.0, min(pow(s5, k1.z), 1.0), s5 > 0.0);
    let col = probe_radiance_h(-o, -o.y * 0.75, 6.0) * g.quality.y;
    return vec4<f32>(col * a, a);
}

fn field_color(i: VOut) -> vec4<f32> {
    if (mat.extra2.w > 2.5) { return ground_fog(i); }
    if (mat.extra2.w > 0.5) { return additive_glow(i); }
    let t = g.quality2.w;
    let c = mat.detail.rgb;
    // vitesse, épaisseur, répétition du bruit, part du bruit
    let k0 = mat.eco_layer[0];
    // `Hottness`, `BackFaceFadeDis`, `ForceFieldOpacity`, `ReduceBloom`
    let k1 = mat.eco_layer[1];
    // `FadeModelMaterial`, `ColorMapTiling`, `AutoTileFreq`, texture `Color` présente
    let k2 = mat.eco_layer[2];
    let to_cam = g.cam_pos.xyz - i.wpos;
    let z = length(to_cam);
    let cv = dot(normalize(i.normal), to_cam / max(z, 1e-4));
    let back = cv < 0.0;
    let planar = mat.eco_layer[3].z > 0.5;
    // reflet rasant ; `_planar` : des deux côtés, sans renfort du bord ni fondu des faces arrière
    let f = max(min(1.0 - select(cv, abs(cv), planar), 1.0) - 0.2, 0.0);
    let x = 0.2 + f;
    var fres = f + select(2.0 * x * x * x, 0.0, back || planar);
    if (back && !planar) {
        fres = fres * (1.0 - min(z / max(k1.y, 1e-3), 1.0));
    }
    // bruit
    let s = t * k0.x;
    let p = i.wpos * k0.z;
    let n_a = ff_ridge(
        vec3<f32>(p.x - (sin(s) + 1.0) * 0.5, p.y - s, p.z),
        vec3<f32>(p.y + 0.3 * s, p.x + (cos(0.3 * s) + 1.0) * 0.5, p.z),
    );
    let q = p * 0.25;
    let n_b = ff_ridge(
        vec3<f32>(q.x - (sin(0.05 * t) + 1.0) * 0.5, q.y - 0.05 * t, q.z),
        vec3<f32>(q.y + 0.015 * t, q.x + (cos(0.015 * t) + 1.0) * 0.5, q.z),
    );
    let h = k1.x + 1.0;
    let col_a = pow(max(n_a * c * (h * 0.5), vec3<f32>(1e-6)), vec3<f32>(h));
    let a0 = (0.5 * pow(n_b, 4.75682831) + pow(n_a, exp2((1.0 - k0.y) * 9.0)) + 0.02) * fres;
    let rgb0 = (0.5 * n_b * c + col_a + 0.5 * c) * fres;
    // texture `Color` : deux échelles en puissances de 2 selon log2(10 / distance), 15 pour les portes
    var cs = vec4<f32>(0.0);
    if (k2.w > 0.5) {
        let lg = log2(select(10.0, 15.0, planar) / max(z, 1e-3)) * k2.z;
        let fl = floor(lg);
        let sc = t * mat.eco_layer[3].xy;
        // répétition puis défilement ; `_planar` : défilement puis répétition
        let s1 = max(exp2(fl), 1.0);
        let s2 = max(exp2(fl + 1.0), 1.0);
        let uv1 = select(i.uv * k2.y * s1 + sc, (i.uv * s1 + sc) * k2.y, planar);
        let uv2 = select(i.uv * k2.y * s2 + sc, (i.uv * s2 + sc) * k2.y, planar);
        cs = mix(textureSample(t_diffuse, s_main, uv1), textureSample(t_diffuse, s_main, uv2), lg - fl);
    }
    var col = vec4<f32>(rgb0 * (1.0 - cs.a) * a0, a0) * k0.w + vec4<f32>(cs.rgb * cs.a, cs.a);
    // contact avec le décor derrière : couleur de la couche large, × (`Hottness` + 1) × 10 sauf sur
    // les portes
    let gap = abs(ff_scene_dist(i.clip.xy, i.wpos, z) - z);
    let y = clamp(gap / ((1.0 + z) * max(0.09 * k0.y, 0.01)), 0.0, 1.0);
    let beam = y * y * y * (y * (6.0 * y - 15.0) + 10.0);
    col = mix(vec4<f32>(n_b * c * select(h * 10.0, 1.0, planar), clamp(gap * 32.0, 0.0, 1.0)), col, beam);
    // brouillard, en radiance comme le reste (12 fois l'unité du studio)
    let ft = fog_terms(-to_cam / max(z, 1e-4), z);
    let fog = clamp(ft.a, 0.0, 1.0);
    let inv = (1.0 - fog) * (1.0 - fog);
    let a = clamp(col.a * (1.0 - fog) * k2.x, 0.0, 1.0);
    let rgb = mix(col.rgb, ft.rgb * 12.0, fog);
    // sortie du jeu : radiance / point blanc + opacité × couleur, en unités de l'image ; ×
    // `skyp.y` (point blanc / 12) : en unités du studio
    let wp = 12.0 * g.skyp.y;
    let op = k1.z * inv;
    let out_a = clamp(op + a, 0.0, 1.0);
    let out_rgb = rgb * exp2(a * 8.0 - 4.0) * clamp(wp * (1.0 - k1.w), 0.0, 1.0) / 12.0 + op * c * g.skyp.y;
    // mélange du jeu : SRCALPHA et ONE (additif) ou INVSRCALPHA, ici en prémultiplié
    let cover = select(out_a, 0.0, mat.detail.w > 0.5);
    // décor vu à travers, déformé
    var shift = vec3<f32>(0.0);
    if (mat.eco_layer[3].w > 0.5) {
        shift = screen_shift(i.clip, ff_distortion(i, z, f)) * (1.0 - cover);
    }
    return vec4<f32>(out_rgb * out_a * g.quality.y + shift, cover);
}

// champ de force : translucide, sans ambiance à occulter (voir `SceneOut`)
@fragment
fn fs_field(i: VOut) -> SceneOut {
    return scene_out(field_color(i));
}
