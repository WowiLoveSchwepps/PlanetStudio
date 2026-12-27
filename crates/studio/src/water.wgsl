// Eau du décor (matériaux `Water`, `StreamWater`, `SwampWater` : effet `Water2013` du jeu ; plus bas,
// l'eau des cartes d'aujourd'hui, `recent_water`). Ajouté
// au module des champs de force (`forcefield.wgsl`), qui lit la profondeur de l'image.
//
// Le jeu écrit la surface de l'eau dans son G-buffer avec un alpha (passe `Normal`, désassemblée) :
// sat(8 d) · min(0,75 + 0,01 d + couverture, 1), où d est la hauteur d'eau au-dessus du fond vu à
// travers (sa passe `WaterDepth` : écart des deux points projeté sur la verticale). Le fond se
// devine donc sous l'eau (25 %), de moins en moins avec la profondeur (opaque à 25 m), et le bord
// s'efface sur les 12 derniers centimètres. La couverture : les algues des marais, l'écume du
// bord de la mer (opaques). Le fond et d servent aussi aux caustiques (`water_subsurface`).

// Réfraction (passe `Distortion` de `Water2013`, désassemblée, et passe `distortion` qui l'applique) :
// le jeu note dans un tampon un décalage de l'image, tiré de deux lectures du relief `CausticsNM`
// (G et A, répétées × 5 et × 40 sur `WaterTiling`² × 0,0035 × les UV, ou la position au marais, qui
// défilent de `TexScrollU1`/`V1` × 0,001 par seconde) : mix(a, b, 9,99), ramené à
// ((x · 2 − 1) · 3 − 0,5) · 0,0002. Il le réduit sous l'écume (1 − écume²) et les algues, l'éteint
// au-delà de 30 m de la caméra (carré) et le multiplie jusqu'à 10 sous 5 m. Il écrit la direction
// × sin(longueur · π / 2), ajoutée à un tampon vidé à 0,5 ; la passe finale le relit × 2 − 1 (soit
// deux fois le décalage) et relit l'image décalée d'autant × diagonale / 16 pixels, là seulement où
// le point décalé est lui aussi sous l'eau (ici : plus loin que la surface). Quelques pixels au
// plus, près de la caméra. Rend le décalage en pixels.
fn water_refraction(i: VOut, z: f32, d: f32) -> vec2<f32> {
    let k0 = mat.eco_layer[0];
    let k1 = mat.eco_layer[1];
    let swamp = mat.eco_layer[2].z > 2.5;
    let t = select(0.0, g.quality2.w, g.quality2.z > 0.5);
    let p = select(i.uv, i.wpos.xz, swamp);
    let uv = (p * (k0.x * 0.0035) + k0.yz * (0.001 * t)) * k0.x;
    let a = textureSample(t_dsel, s_tex, uv * 5.0);
    let b = textureSample(t_dsel, s_tex, uv * 40.0);
    var off = ((mix(a.ga, b.ga, 9.99) * 2.0 - 1.0) * 3.0 - 0.5) * 0.0002;
    let foam = min(pow(1.0 - clamp(d - k1.x, 0.0, 1.0), k1.y) * 1.5, 1.0) * min(clamp((15.0 - z) / 15.0, 0.0, 1.0) + 0.25, 1.0);
    off *= 1.0 - foam * foam;
    // (marais : les algues la réduisent dans `shade`, qui les calcule)
    let f30 = clamp((30.0 - z) / 30.0, 0.0, 1.0);
    let f5 = clamp((5.0 - z) / 5.0, 0.0, 1.0);
    off *= f30 * f30 * (1.0 + 9.0 * f5 * f5);
    let l = length(off);
    if (l <= 0.0) { return vec2<f32>(0.0); }
    let res = vec2<f32>(textureDimensions(t_fscene));
    return off / l * sin(l * 1.5707963) * (2.0 * length(res) / 16.0);
}

// relief (ramené à [0, 1]) et dose de reflet du fond : copie de l'image des normales, faite avant l'eau
@group(3) @binding(2) var t_fbed: texture_2d<f32>;
// sa lumière d'ambiance, copiée de même
@group(3) @binding(3) var t_famb: texture_2d<f32>;

// Fond vu à travers ce pixel (`water_ground` ; le ciel : très loin, l'eau y est opaque). Rend la
// distance de la surface et la hauteur d'eau.
fn water_depth(i: VOut) -> vec2<f32> {
    let z = distance(g.cam_pos.xyz, i.wpos);
    let dist = ff_scene_dist(i.clip.xy, i.wpos, z);
    let ground = g.cam_pos.xyz + (i.wpos - g.cam_pos.xyz) * (dist / max(z, 1e-4));
    let d = max(i.wpos.y - ground.y, 0.0);
    water_ground = vec4<f32>(ground, d);
    return vec2<f32>(z, d);
}

fn water_color(i: VOut) -> vec4<f32> {
    let zd = water_depth(i);
    let z = zd.x;
    let d = zd.y;
    let c = shade(i);
    let a = clamp(8.0 * d, 0.0, 1.0) * min(0.75 + 0.01 * d + water_cover, 1.0);
    // réfraction : le décor vu à travers est relu décalé (sur la copie de la scène) ; le mélange
    // ajoute l'écart à ce qui est déjà dessiné, et ne change rien sans décalage
    let shift = screen_shift(i.clip, water_refraction(i, z, d));
    return vec4<f32>(c.rgb * a + shift * (1.0 - a), a);
}

// Eau récente (`Water2019`, `Water2022`), d'après les principes de leur shader (désassemblé) :
// - le fond, un peu décalé par les rides (réfraction), est teinté par l'eau : `Tint` × la part de
//   couleur gardée (selon la force du soleil), à la puissance densité × profondeur / 4 ;
// - la couleur propre de l'eau le couvre selon la distance parcourue dans l'eau :
//   1 − 2^(−densité × distance), moins un biais (`fresnel_func.dds` range cette courbe) ;
//   `ScatterLight` : elle est éclairée par le ciel et le soleil, sinon elle garde sa valeur ;
// - la moitié seulement du ciel s'y reflète, selon l'angle (loi de Schlick) × `Reflection`, moins
//   sur le premier mètre du bord ; le soleil y fait un éclat très serré et un halo large ;
// - l'écume (`Foam`) borde les rives si le matériau le demande.
// Les valeurs du jeu sont en radiance, celles du studio valent radiance ÷ 12 (`sky::SUN_REFERENCE`).
const GAME_RADIANCE: f32 = 12.0;

// part de couleur gardée : de `k.y` à `k.x` le jour, de `k.w` à `k.z` la nuit
fn recent_water_gain(k: vec4<f32>, sun: f32) -> f32 {
    if (sun >= 1.0) { return mix(k.y, k.x, clamp((sun - 1.0) / 67.0, 0.0, 1.0)); }
    return mix(k.w, k.z, sun);
}

// pente des rides : trois reliefs répétés sur la position du monde, qui défilent
fn recent_water_slope(p: vec2<f32>, t: f32) -> vec2<f32> {
    let k0 = mat.eco_layer[0];
    let k1 = mat.eco_layer[1];
    let k2 = mat.eco_layer[2];
    let srgb = u32(mat.eco_layer[4].w + 0.5);
    let a = raw_value(textureSample(t_normal, s_tex, p * k0.x + k0.yz * t), f32(srgb & 1u)).xy;
    let b = raw_value(textureSample(t_spec, s_tex, p * k1.x + k1.yz * t), f32((srgb >> 1u) & 1u)).xy;
    let c = raw_value(textureSample(t_camo, s_tex, p * k2.x + k2.yz * t), f32((srgb >> 2u) & 1u)).xy;
    return (a - 0.5) * k0.w + (b - 0.5) * k1.w + (c - 0.5) * k2.w;
}

fn recent_water(i: VOut) -> vec4<f32> {
    let kw = mat.eco_layer[3]; // densité, reflet, réfraction, biais d'opacité
    let ks = mat.eco_layer[4]; // éclairée, base, écume, (sRGB)
    let kf = mat.eco_size[2];  // écume : échelle, exposant, biais, répétitions
    let t = select(0.0, g.quality2.w, g.quality2.z > 0.5);
    let ray = i.wpos - g.cam_pos.xyz;
    let z = max(length(ray), 1e-4);
    let v = -ray / z;
    let p = i.wpos.xz;
    let foot = length(fwidth(p)) * 0.7;

    // rides, et sillage des personnages qui marchent dans l'eau
    var wk = Wake(0.0, 0.0, 0.0, 0.0, vec2<f32>(0.0));
    if (g.wake_n.x > 0.5) { wk = water_wake(p, i.wpos.y, g.quality2.w, foot); }
    let s = recent_water_slope(p, t);
    let up = select(-1.0, 1.0, v.y >= 0.0);
    let n = normalize(vec3<f32>(s.y - wk.slope.x, up, s.x - wk.slope.y));

    // eau traversée : le long du regard (en profondeur de vue) et à la verticale
    let m = transpose(g.view_proj);
    let view_z = dot(m[3], vec4<f32>(i.wpos, 1.0));
    let dist = ff_scene_dist(i.clip.xy, i.wpos, z);
    let through = max(dist / z - 1.0, 0.0) * view_z;
    let deep = max(-ray.y, 0.0) * max(dist / z - 1.0, 0.0);
    let edge = clamp(through, 0.0, 1.0);

    // lumières : soleil (ombres et nuages compris) et ciel
    let l = surface_light();
    let sun = g.sun.rgb * g.sun.w;
    let lit = char_shadow_at(i.wpos, vec3<f32>(0.0, 1.0, 0.0)) * decor_shadow_at(i.wpos, vec3<f32>(0.0, 1.0, 0.0));
    var sky = vec3<f32>(0.32 * g.flags.z);
    if (g.env.x > 0.5) { sky = env_irradiance(env_dir(vec3<f32>(0.0, 1.0, 0.0))) * g.env.w; }
    let force = length(sun) * GAME_RADIANCE;

    // fond réfracté et teinté
    let res = vec2<f32>(textureDimensions(t_fscene));
    let nv = vec2<f32>(dot(n, normalize(m[0].xyz)), dot(n, normalize(m[1].xyz)));
    let off = sin(nv * -25.132741) * (0.5 * kw.z / 512.0 * edge);
    let behind = textureSampleLevel(t_fscene, s_noise3, i.clip.xy / res, 0.0).rgb;
    let bottom = behind + screen_shift(i.clip, off * res);
    let tint = mat.detail.rgb * recent_water_gain(mat.eco_size[0], force);
    let seen = pow(max(tint, vec3<f32>(1.0 / 255.0)), vec3<f32>(0.25 * kw.x * deep));

    // couleur propre de l'eau
    let cover = clamp(1.0 - exp2(-kw.x * through) - kw.w, 0.0, 1.0);
    var own = tint / GAME_RADIANCE;
    if (ks.x > 0.5) {
        let enter = 1.0 - pow(clamp(1.0 - l.y, 0.0, 1.0), 5.0);
        own = tint * ((sky + sun * (lit * enter)) / 3.0 + ks.y / GAME_RADIANCE);
    }
    own = mix(own, WAKE_MILKY * (sky + sun * lit), wk.churn * 0.5);

    // reflet du ciel et du soleil
    let ndv = min(abs(dot(n, v)), 1.0);
    let fres = min((0.02 + 0.98 * pow(1.0 - ndv, 5.0)) * kw.y, 1.0) * edge;
    // (le jeu réfléchit le regard sur un plan d'eau lisse, puis écarte le point visé selon la pente
    // des rides, de 1 m près de l'œil à 30 m au-delà de 110 m : le reflet reste au-dessus de l'horizon)
    let away = 1.0 + 29.0 * clamp((z - 10.0) * 0.01, 0.0, 1.0);
    let r = normalize(vec3<f32>(ray.x + n.x * away, abs(ray.y), ray.z + n.z * away));
    // Ciel et brume : le jeu les lit avec l'axe X retourné, son reflet est donc inversé d'est en ouest
    // (lu dans son shader, mesuré dos au soleil sur le lac d'Esamir). Le jeu y ajoute en option le
    // décor vu à l'écran (`g_WaterReflectionTexture`) : essayé, il tachait les mares.
    let m_dir = vec3<f32>(-r.x, r.y, r.z);
    let haze = fog_terms(m_dir, 1.0e6);
    let mirror = mix(sky_color(m_dir) / max(g.quality.y, 1e-3), haze.rgb, haze.a) * 0.5;
    // (éclat du soleil élargi là où la normale varie d'un pixel à l'autre : sinon il scintille)
    let dx = dpdx(n);
    let dy = dpdy(n);
    let shin = 1.0 / (1.0 / 1536.0 + min(0.25 * (dot(dx, dx) + dot(dy, dy)), 0.1) * g.quality2.x);
    let glint = pow(max(dot(n, normalize(l + v)), 0.0), shin) * (shin + 6.0) / 8.0 * lit;
    let halo = pow(max(dot(l, reflect(-v, n)), 0.0), 16.0);
    let top = mirror + sun * ((glint + halo) * max(dot(n, l), 0.0));

    // part du fond encore vue, et lumière ajoutée par l'eau
    var keep = seen * ((1.0 - cover) * (1.0 - fres));
    var add = own * (cover * (1.0 - fres)) + top * fres;

    // écume du bord
    if (ks.z > 0.5) {
        let uv = (p * 0.015714 + mat.eco_size[3].xy * (t * 0.0075)) * (kf.w * kf.x);
        let f = textureSample(t_diffuse, s_tex, uv);
        let near = min(clamp((15.0 - view_z) / 15.0, 0.0, 1.0) + 0.25, 1.0);
        let k = min(pow(1.0 - clamp(deep - kf.z, 0.0, 1.0), kf.y) * 1.5, 1.0) * near * f.a;
        add = mix(add, f.rgb * recent_water_gain(mat.eco_size[1], force) * (sky + sun * lit), k);
        keep *= 1.0 - k;
    }
    add = mix(add, WAKE_FOAM * (sky + sun * lit), wk.foam);
    keep *= 1.0 - wk.foam;

    // brume : le fond l'a déjà reçue, l'eau la reçoit pour sa part (brume affine en la couleur)
    let air = apply_fog_shadowed(sun_shafts(add * g.quality.y, i.wpos, i.clip.xy), i.wpos);
    let through_air = add * (g.quality.y * shafts_keep(i.wpos) * fog_keep(i.wpos));
    let c = bottom * keep + through_air + (air - through_air) * (vec3<f32>(1.0) - keep);
    // mélange : la part du fond déjà dessiné, l'écart de teinte ajouté à part
    let left = luma(keep);
    return vec4<f32>(c - behind * left, 1.0 - left);
}

// Eau des marais : elle remplace le fond (couleur, ambiance, rugosité pour les reflets d'écran, relief),
// sauf sa dose de reflet, et s'efface sur les 12 premiers centimètres. Ce qui se voit du fond à travers
// est mélangé à sa couleur avant l'éclairage (voir `shade`).
@fragment
fn fs_swamp(i: VOut) -> MeshOut {
    let bed = textureLoad(t_fbed, vec2<i32>(i.clip.xy), 0);
    var n = bed.xyz * 2.0 - 1.0;
    // (rien de dessiné derrière : normale nulle)
    n = select(vec3<f32>(0.0, 1.0, 0.0), n, dot(n, n) > 0.1);
    water_bed = vec4<f32>(normalize(n), clamp(bed.w, 0.0, 1.0));
    let zd = water_depth(i);
    let edge = clamp(8.0 * zd.y, 0.0, 1.0);
    // lumière du fond, débarrassée de la brume qui le sépare de l'œil (au plus 60 m sous la surface)
    let ray = water_ground.xyz - i.wpos;
    let p = i.wpos + ray * min(1.0, 60.0 / max(length(ray), 1e-3));
    let air = apply_fog_shadowed(sun_shafts(vec3<f32>(0.0), p, i.clip.xy), p);
    let k = 1.0 / (max(shafts_keep(p) * fog_keep(p), 0.02) * max(g.quality.y, 1e-3));
    water_behind = max(textureLoad(t_fscene, vec2<i32>(i.clip.xy), 0).rgb - air, vec3<f32>(0.0)) * k;
    water_shift = screen_shift(i.clip, water_refraction(i, zd.x, zd.y)) * k;
    let c = shade(i);
    if (edge <= 0.0) { discard; }
    let amb = textureLoad(t_famb, vec2<i32>(i.clip.xy), 0);
    let m = normalize(mix(water_bed.xyz, shade_n, edge) + vec3<f32>(0.0, 1e-4, 0.0));
    return MeshOut(vec4<f32>(c.rgb * edge, edge), mix(amb, vec4<f32>(shade_amb, shade_rough), edge), vec4<f32>(m * 0.5 + 0.5, bed.w));
}

// eau : translucide, sans ambiance à occulter (voir `SceneOut`) ; elle estompe celle du fond
@fragment
fn fs_water(i: VOut) -> SceneOut {
    if (mat.detail.w > 0.5) { return scene_out(recent_water(i)); }
    return scene_out(water_color(i));
}
