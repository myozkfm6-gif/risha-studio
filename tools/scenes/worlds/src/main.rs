fn main(){let a:Vec<String>=std::env::args().collect();let l=risha_core::io::decode(&std::fs::read(&a[1]).unwrap()).unwrap();
let mut o=serde_json::Map::new();
for f in a[2].split(','){let f:f32=f.parse().unwrap();let c=risha_core::render::frame_ctx(&l.doc,f);let mut m=serde_json::Map::new();
for(i,b)in l.doc.bones.iter().enumerate(){let w=&c.world[i];m.insert(b.id.to_string(),serde_json::json!([w.a,w.b,w.c,w.d,w.tx,w.ty]));}
o.insert(format!("{}",f),m.into());}
println!("{}",serde_json::Value::Object(o));}
