// Eau du décor (matériaux `Water`, `StreamWater`, `SwampWater` : effet `Water2013` du jeu). Ajouté
// au module des champs de force (`forcefield.wgsl`), qui lit la profondeur de l'image.
//
// Le jeu écrit la surface de l'eau dans son G-buffer avec un alpha (passe `Normal`, désassemblée) :
// sat(8 d) · min(0,75 + 0,01 d + couverture, 1), où d est la hauteur d'eau au-dessus du fond vu à
// travers (sa passe `WaterDepth` : écart des deux points projeté sur la verticale). Le fond se
// devine donc sous l'eau (25 %), de moins en moins avec la profondeur (opaque à 25 m), et le bord
// s'efface sur les 12 derniers centimètres. La couverture : les algues des marais, l'écume du
// bord de la mer (opaques). Le fond et d servent aussi aux caustiques (`water_subsurface`).

// copie de la scène dessinée avant l'eau (sans anticrénelage), relue décalée
@group(3) @binding(1) var t_fscene: texture_2d<f32>;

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
    if (swamp) { off *= 1.0 - water_cover; }
    let f30 = clamp((30.0 - z) / 30.0, 0.0, 1.0);
    let f5 = clamp((5.0 - z) / 5.0, 0.0, 1.0);
    off *= f30 * f30 * (1.0 + 9.0 * f5 * f5);
    let l = length(off);
    if (l <= 0.0) { return vec2<f32>(0.0); }
    let res = vec2<f32>(textureDimensions(t_fscene));
    return off / l * sin(l * 1.5707963) * (2.0 * length(res) / 16.0);
}

@fragment
fn fs_water(i: VOut) -> @location(0) vec4<f32> {
    let z = distance(g.cam_pos.xyz, i.wpos);
    // fond vu à travers ce pixel (le ciel : très loin, l'eau y est opaque)
    let dist = ff_scene_dist(i.clip.xy, i.wpos, z);
    let ground = g.cam_pos.xyz + (i.wpos - g.cam_pos.xyz) * (dist / max(z, 1e-4));
    let d = max(i.wpos.y - ground.y, 0.0);
    water_ground = vec4<f32>(ground, d);
    let c = shade(i);
    let a = clamp(8.0 * d, 0.0, 1.0) * min(0.75 + 0.01 * d + water_cover, 1.0);
    // réfraction : le décor vu à travers est relu décalé (sur la copie de la scène) ; le mélange
    // ajoute l'écart à ce qui est déjà dessiné, et ne change rien sans décalage
    let res = vec2<f32>(textureDimensions(t_fscene));
    let here = clamp(i.clip.xy, vec2<f32>(0.5), res - 0.5);
    var q = clamp(here + water_refraction(i, z, d), vec2<f32>(0.5), res - 0.5);
    // (le point décalé doit être derrière la surface, pas un objet devant l'eau)
    if (textureLoad(t_fdepth, vec2<i32>(q), 0) >= i.clip.z) { q = here; }
    let shift = textureSampleLevel(t_fscene, s_noise3, q / res, 0.0).rgb - textureSampleLevel(t_fscene, s_noise3, here / res, 0.0).rgb;
    return vec4<f32>(c.rgb * a + shift * (1.0 - a), a);
}
