#[cfg(test)]
mod tests {
    use curio_core::AssetCommon;
    use piles::PieceModelAsset;

    // one red triangle, its node moved 5 along x and mirrored along z
    fn glb() -> Vec<u8> {
        let points: [f32; 9] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 1.0];
        let binary: Vec<u8> = points.iter().flat_map(|x| x.to_le_bytes()).collect();
        let mut json = r#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0,"translation":[5,0,0],"scale":[1,1,-1]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0},"material":0}]}],"materials":[{"pbrMetallicRoughness":{"baseColorFactor":[1,0,0,1]}}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,1]}],"bufferViews":[{"buffer":0,"byteLength":36}],"buffers":[{"byteLength":36}]}"#
            .as_bytes()
            .to_vec();
        while !json.len().is_multiple_of(4) {
            json.push(b' ');
        }
        let mut out = b"glTF".to_vec();
        let number = |out: &mut Vec<u8>, x: usize| out.extend((x as u32).to_le_bytes());
        number(&mut out, 2);
        number(&mut out, 12 + 8 + json.len() + 8 + binary.len());
        number(&mut out, json.len());
        out.extend(b"JSON");
        out.extend(&json);
        number(&mut out, binary.len());
        out.extend(b"BIN\0");
        out.extend(&binary);
        out
    }

    #[test]
    fn a_glb_is_read_as_plain_data() {
        let model = PieceModelAsset::from_bits(&glb()).model;
        assert_eq!(
            model
                .vertices
                .iter()
                .map(|v| v.position)
                .collect::<Vec<_>>(),
            [[5.0, 0.0, 0.0], [6.0, 0.0, 0.0], [5.0, 1.0, -1.0]]
        );
        // turned round, because its node is a mirror image
        assert_eq!(model.triangles, [([0, 2, 1], 0)]);
        assert_eq!(model.pictures[0].rgba, [255, 0, 0, 255]);
    }

    #[test]
    fn what_is_not_a_glb_is_empty() {
        for bits in [vec![], b"glTF".to_vec(), glb()[..80].to_vec()] {
            assert!(PieceModelAsset::from_bits(&bits).model.is_empty());
        }
    }
}
