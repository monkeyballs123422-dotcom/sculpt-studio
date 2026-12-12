use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

use crate::mesh::Mesh;

/// Binary FBX 7.4 writer. One mesh model, one material, per-corner normals,
/// UVs and vertex colours. No texture is packed; use the OBJ export for that.
const VERSION: u32 = 7400;

const FOOTER_ID: [u8; 16] = [
    0xfa, 0xbc, 0xab, 0x09, 0xd0, 0xc8, 0xd4, 0x66, 0xb1, 0x76, 0xfb, 0x83, 0x1c, 0xf7, 0x26, 0x7e,
];
const FOOTER_MAGIC: [u8; 16] = [
    0xf8, 0x5a, 0x8c, 0x6a, 0xde, 0xf5, 0xd9, 0x7e, 0xec, 0xe9, 0x0c, 0xe3, 0x75, 0x8f, 0x29, 0x0b,
];

const GEOMETRY_ID: i64 = 1_000_000;
const MODEL_ID: i64 = 2_000_000;
const MATERIAL_ID: i64 = 3_000_000;
const DOCUMENT_ID: i64 = 4_000_000;

enum Prop {
    S(String),
    I(i32),
    L(i64),
    D(f64),
    Ds(Vec<f64>),
    Is(Vec<i32>),
    B(bool),
}

struct Node {
    name: &'static str,
    props: Vec<Prop>,
    kids: Vec<Node>,
}

impl Node {
    fn new(name: &'static str) -> Self {
        Node {
            name,
            props: Vec::new(),
            kids: Vec::new(),
        }
    }

    fn with(name: &'static str, props: Vec<Prop>) -> Self {
        Node {
            name,
            props,
            kids: Vec::new(),
        }
    }

    fn kid(mut self, child: Node) -> Self {
        self.kids.push(child);
        self
    }
}

fn p(name: &str, values: [f64; 3]) -> Node {
    let mut props = vec![
        Prop::S(name.to_string()),
        Prop::S(name.to_string()),
        Prop::S(String::new()),
        Prop::S("A".to_string()),
    ];
    for v in values {
        props.push(Prop::D(v));
    }
    Node::with("P", props)
}

struct Out {
    data: Vec<u8>,
}

impl Out {
    fn u8(&mut self, v: u8) {
        self.data.push(v);
    }

    fn u32(&mut self, v: u32) {
        self.data.extend_from_slice(&v.to_le_bytes());
    }

    fn zeros(&mut self, count: usize) {
        self.data.resize(self.data.len() + count, 0);
    }

    fn patch_u32(&mut self, at: usize, v: u32) {
        self.data[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }

    fn prop(&mut self, prop: &Prop) {
        match prop {
            Prop::S(s) => {
                self.u8(b'S');
                self.u32(s.len() as u32);
                self.data.extend_from_slice(s.as_bytes());
            }
            Prop::I(v) => {
                self.u8(b'I');
                self.data.extend_from_slice(&v.to_le_bytes());
            }
            Prop::L(v) => {
                self.u8(b'L');
                self.data.extend_from_slice(&v.to_le_bytes());
            }
            Prop::D(v) => {
                self.u8(b'D');
                self.data.extend_from_slice(&v.to_le_bytes());
            }
            Prop::Ds(values) => {
                self.u8(b'd');
                self.u32(values.len() as u32);
                self.u32(0); // no compression
                self.u32((values.len() * 8) as u32);
                for v in values {
                    self.data.extend_from_slice(&v.to_le_bytes());
                }
            }
            Prop::Is(values) => {
                self.u8(b'i');
                self.u32(values.len() as u32);
                self.u32(0);
                self.u32((values.len() * 4) as u32);
                for v in values {
                    self.data.extend_from_slice(&v.to_le_bytes());
                }
            }
            Prop::B(v) => {
                self.u8(b'C');
                self.u8(u8::from(*v));
            }
        }
    }

    /// A node record: header, name, properties, children, null record.
    fn node(&mut self, node: &Node) {
        let start = self.data.len();
        self.zeros(12);
        let name = node.name.as_bytes();
        self.u8(name.len() as u8);
        self.data.extend_from_slice(name);

        let props_at = self.data.len();
        for prop in &node.props {
            self.prop(prop);
        }
        let props_len = (self.data.len() - props_at) as u32;

        for kid in &node.kids {
            self.node(kid);
        }
        self.zeros(13);

        self.patch_u32(start, self.data.len() as u32);
        self.patch_u32(start + 4, node.props.len() as u32);
        self.patch_u32(start + 8, props_len);
    }
}

fn build(mesh: &Mesh) -> Vec<u8> {
    let triangles = mesh.indices.len();
    let has_uv = mesh.uvs.iter().any(|uv| uv.x != 0.0 || uv.y != 0.0);

    let mut vertices = Vec::with_capacity(mesh.positions.len() * 3);
    for p in &mesh.positions {
        vertices.push(p.x as f64);
        vertices.push(p.y as f64);
        vertices.push(p.z as f64);
    }

    // FBX ends each polygon with the bitwise NOT of the last index.
    let mut polygon_index = Vec::with_capacity(triangles * 3);
    for tri in &mesh.indices {
        polygon_index.push(tri[0] as i32);
        polygon_index.push(tri[1] as i32);
        polygon_index.push(!(tri[2] as i32));
    }

    let mut normals = Vec::with_capacity(triangles * 9);
    let mut uvs = Vec::with_capacity(triangles * 6);
    let mut colors = Vec::with_capacity(triangles * 12);
    for tri in &mesh.indices {
        for &index in tri {
            let n = mesh.normals[index as usize];
            normals.push(n.x as f64);
            normals.push(n.y as f64);
            normals.push(n.z as f64);
        }
        if has_uv {
            for &index in tri {
                let uv = mesh.uvs[index as usize];
                uvs.push(uv.x as f64);
                uvs.push(uv.y as f64);
            }
        }
        for &index in tri {
            let c = color3(mesh.colors[index as usize]);
            colors.push(c[0]);
            colors.push(c[1]);
            colors.push(c[2]);
            colors.push(1.0);
        }
    }

    let mut geometry = Node::with(
        "Geometry",
        vec![
            Prop::L(GEOMETRY_ID),
            Prop::S("Geometry::sculpt\u{0}\u{1}Geometry".into()),
            Prop::S("Mesh".into()),
        ],
    )
    .kid(Node::with("Vertices", vec![Prop::Ds(vertices)]))
        .kid(Node::with("PolygonVertexIndex", vec![Prop::Is(polygon_index)]));

    let mut layer = Node::with("Layer", vec![Prop::I(0)])
        .kid(Node::with("Version", vec![Prop::I(100)]))
        .kid(
            Node::new("LayerElement")
                .kid(Node::with("Type", vec![Prop::S("LayerElementNormal".into())]))
                .kid(Node::with("TypedIndex", vec![Prop::I(0)])),
        )
        .kid(
            Node::new("LayerElement")
                .kid(Node::with("Type", vec![Prop::S("LayerElementColor".into())]))
                .kid(Node::with("TypedIndex", vec![Prop::I(0)])),
        );
    if has_uv {
        layer = layer.kid(
            Node::new("LayerElement")
                .kid(Node::with("Type", vec![Prop::S("LayerElementUV".into())]))
                .kid(Node::with("TypedIndex", vec![Prop::I(0)])),
        );
    }

    geometry = geometry
        .kid(
            Node::with("LayerElementNormal", vec![Prop::I(0)])
                .kid(Node::with("Version", vec![Prop::I(101)]))
                .kid(Node::with("Name", vec![Prop::S(String::new())]))
                .kid(Node::with(
                    "MappingInformationType",
                    vec![Prop::S("ByPolygonVertex".into())],
                ))
                .kid(Node::with(
                    "ReferenceInformationType",
                    vec![Prop::S("Direct".into())],
                ))
                .kid(Node::with("Normals", vec![Prop::Ds(normals)])),
        )
        .kid(
            Node::with("LayerElementColor", vec![Prop::I(0)])
                .kid(Node::with("Version", vec![Prop::I(101)]))
                .kid(Node::with("Name", vec![Prop::S(String::new())]))
                .kid(Node::with(
                    "MappingInformationType",
                    vec![Prop::S("ByPolygonVertex".into())],
                ))
                .kid(Node::with(
                    "ReferenceInformationType",
                    vec![Prop::S("Direct".into())],
                ))
                .kid(Node::with("Colors", vec![Prop::Ds(colors)])),
        );
    if has_uv {
        geometry = geometry.kid(
            Node::with("LayerElementUV", vec![Prop::I(0)])
                .kid(Node::with("Version", vec![Prop::I(101)]))
                .kid(Node::with("Name", vec![Prop::S("UVMap".into())]))
                .kid(Node::with(
                    "MappingInformationType",
                    vec![Prop::S("ByPolygonVertex".into())],
                ))
                .kid(Node::with(
                    "ReferenceInformationType",
                    vec![Prop::S("Direct".into())],
                ))
                .kid(Node::with("UV", vec![Prop::Ds(uvs)])),
        );
    }
    geometry = geometry.kid(layer);

    let model = Node::with("Model", vec![
            Prop::L(MODEL_ID),
            Prop::S("Model::sculpt\u{0}\u{1}Model".into()),
            Prop::S("Mesh".into()),
        ])
        .kid(Node::with("Version", vec![Prop::I(232)]))
        .kid(
            Node::with("Properties70", Vec::new())
                .kid(p("Lcl Translation", [0.0, 0.0, 0.0]))
                .kid(p("Lcl Rotation", [0.0, 0.0, 0.0]))
                .kid(p("Lcl Scaling", [1.0, 1.0, 1.0])),
        )
        .kid(Node::with("Shading", vec![Prop::B(true)]))
        .kid(Node::with("Culling", vec![Prop::S("CullingOff".into())]));

    let material = Node::with(
        "Material",
        vec![
            Prop::L(MATERIAL_ID),
            Prop::S("Material::sculptMat\u{0}\u{1}Material".into()),
            Prop::S(String::new()),
        ],
    )
    .kid(Node::with("Version", vec![Prop::I(102)]))
    .kid(Node::with("ShadingModel", vec![Prop::S("phong".into())]))
    .kid(Node::with("MultiLayer", vec![Prop::B(false)]))
    .kid(
        Node::with("Properties70", Vec::new())
            .kid(pc("DiffuseColor", [0.9, 0.9, 0.9]))
            .kid(pc("SpecularColor", [0.08, 0.08, 0.08]))
            .kid(pc("EmissiveColor", [0.0, 0.0, 0.0])),
    );

    let objects = Node::new("Objects")
        .kid(geometry)
        .kid(model)
        .kid(material);

    let connections = Node::new("Connections")
        .kid(Node::with(
            "C",
            vec![
                Prop::S("OO".into()),
                Prop::L(GEOMETRY_ID),
                Prop::L(MODEL_ID),
            ],
        ))
        .kid(Node::with(
            "C",
            vec![Prop::S("OO".into()), Prop::L(MODEL_ID), Prop::L(0)],
        ))
        .kid(Node::with(
            "C",
            vec![
                Prop::S("OO".into()),
                Prop::L(MATERIAL_ID),
                Prop::L(MODEL_ID),
            ],
        ));

    let header = Node::new("FBXHeaderExtension")
        .kid(Node::with("FBXHeaderVersion", vec![Prop::I(1003)]))
        .kid(Node::with("FBXVersion", vec![Prop::I(VERSION as i32)]))
        .kid(
            Node::new("CreationTimeStamp")
                .kid(Node::with("Version", vec![Prop::I(1000)]))
                .kid(Node::with("Year", vec![Prop::I(2026)]))
                .kid(Node::with("Month", vec![Prop::I(12)]))
                .kid(Node::with("Day", vec![Prop::I(12)]))
                .kid(Node::with("Hour", vec![Prop::I(0)]))
                .kid(Node::with("Minute", vec![Prop::I(0)]))
                .kid(Node::with("Second", vec![Prop::I(0)]))
                .kid(Node::with("Millisecond", vec![Prop::I(0)])),
        )
        .kid(Node::with("Creator", vec![Prop::S("Sculpt Studio".into())]));

    let settings = Node::new("GlobalSettings")
        .kid(Node::with("Version", vec![Prop::I(1000)]))
        .kid(
            Node::with("Properties70", Vec::new())
                .kid(Node::with(
                    "P",
                    vec![
                        Prop::S("UpAxis".into()),
                        Prop::S("int".into()),
                        Prop::S("Integer".into()),
                        Prop::S(String::new()),
                        Prop::I(1),
                    ],
                ))
                .kid(Node::with(
                    "P",
                    vec![
                        Prop::S("UpAxisSign".into()),
                        Prop::S("int".into()),
                        Prop::S("Integer".into()),
                        Prop::S(String::new()),
                        Prop::I(1),
                    ],
                ))
                .kid(Node::with(
                    "P",
                    vec![
                        Prop::S("FrontAxis".into()),
                        Prop::S("int".into()),
                        Prop::S("Integer".into()),
                        Prop::S(String::new()),
                        Prop::I(2),
                    ],
                ))
                .kid(Node::with(
                    "P",
                    vec![
                        Prop::S("FrontAxisSign".into()),
                        Prop::S("int".into()),
                        Prop::S("Integer".into()),
                        Prop::S(String::new()),
                        Prop::I(1),
                    ],
                ))
                .kid(Node::with(
                    "P",
                    vec![
                        Prop::S("CoordAxis".into()),
                        Prop::S("int".into()),
                        Prop::S("Integer".into()),
                        Prop::S(String::new()),
                        Prop::I(0),
                    ],
                ))
                .kid(Node::with(
                    "P",
                    vec![
                        Prop::S("CoordAxisSign".into()),
                        Prop::S("int".into()),
                        Prop::S("Integer".into()),
                        Prop::S(String::new()),
                        Prop::I(1),
                    ],
                ))
                .kid(Node::with(
                    "P",
                    vec![
                        Prop::S("UnitScaleFactor".into()),
                        Prop::S("double".into()),
                        Prop::S("Number".into()),
                        Prop::S(String::new()),
                        Prop::D(100.0),
                    ],
                ))
                .kid(Node::with(
                    "P",
                    vec![
                        Prop::S("OriginalUnitScaleFactor".into()),
                        Prop::S("double".into()),
                        Prop::S("Number".into()),
                        Prop::S(String::new()),
                        Prop::D(100.0),
                    ],
                )),
        );

    let definitions = Node::new("Definitions")
        .kid(Node::with("Version", vec![Prop::I(100)]))
        .kid(Node::with("Count", vec![Prop::I(3)]))
        .kid(
            Node::with("ObjectType", vec![Prop::S("Model".into())])
                .kid(Node::with("Count", vec![Prop::I(1)])),
        )
        .kid(
            Node::with("ObjectType", vec![Prop::S("Geometry".into())])
                .kid(Node::with("Count", vec![Prop::I(1)])),
        )
        .kid(
            Node::with("ObjectType", vec![Prop::S("Material".into())])
                .kid(Node::with("Count", vec![Prop::I(1)])),
        );

    let documents = Node::new("Documents")
        .kid(Node::with("Count", vec![Prop::I(1)]))
        .kid(Node::with(
            "Document",
            vec![
                Prop::L(DOCUMENT_ID),
                Prop::S("Scene".into()),
                Prop::S("Scene".into()),
            ],
        ));

    let mut out = Out { data: Vec::new() };
    out.data
        .extend_from_slice(b"Kaydara FBX Binary  \x00\x1a\x00");
    out.u32(VERSION);

    for top in [
        header,
        settings,
        documents,
        definitions,
        objects,
        connections,
    ] {
        out.node(&top);
    }
    out.zeros(13);

    // Footer: fixed id, pad to 16 bytes, four zeros, the version, 120 zeros,
    // then the closing magic.
    out.data.extend_from_slice(&FOOTER_ID);
    let pad = (16 - (out.data.len() % 16)) % 16;
    out.zeros(pad);
    out.u32(0);
    out.u32(VERSION);
    out.zeros(120);
    out.data.extend_from_slice(&FOOTER_MAGIC);
    out.zeros(4);

    out.data
}

fn pc(name: &str, values: [f64; 3]) -> Node {
    let mut props = vec![
        Prop::S(name.to_string()),
        Prop::S("ColorRGB".to_string()),
        Prop::S("Color".to_string()),
        Prop::S("A".to_string()),
    ];
    for v in values {
        props.push(Prop::D(v));
    }
    Node::with("P", props)
}

fn color3(color: glam::Vec3) -> [f64; 3] {
    [
        color.x.clamp(0.0, 1.0) as f64,
        color.y.clamp(0.0, 1.0) as f64,
        color.z.clamp(0.0, 1.0) as f64,
    ]
}

pub fn export(mesh: &Mesh, path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let data = build(mesh);
    let mut file = File::create(path)?;
    file.write_all(&data)
}
