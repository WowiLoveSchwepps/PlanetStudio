// Eau du décor (matériaux `Water`, `StreamWater`, `SwampWater` : effet `Water2013` du jeu). Ajouté
// au module des champs de force (`forcefield.wgsl`), qui lit la profondeur de l'image.
//
// Le jeu écrit la surface de l'eau dans son G-buffer avec un alpha (passe `Normal`, désassemblée) :
// sat(8 d) · min(0,75 + 0,01 d + couverture, 1), où d est la hauteur d'eau au-dessus du fond vu à
// travers (sa passe `WaterDepth` : écart des deux points projeté sur la verticale). Le fond se
// devine donc sous l'eau (25 %), de moins en moins avec la profondeur (opaque à 25 m), et le bord
// s'efface sur les 12 derniers centimètres. La couverture : les algues des marais, l'écume du
// bord de la mer (opaques). Le fond et d servent aussi aux caustiques (`water_subsurface`).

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
    return vec4<f32>(c.rgb * a, a);
}
