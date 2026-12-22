use super::{math::*, mesh, stadium};
use js_sys::Float32Array;
use std::collections::HashMap;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    HtmlCanvasElement, HtmlImageElement, WebGl2RenderingContext as Gl, WebGlBuffer, WebGlProgram, WebGlTexture, WebGlUniformLocation,
};

type Result<T> = std::result::Result<T, JsValue>;
struct Batch {
    gl: Gl,
    buffer: WebGlBuffer,
    count: i32,
}
impl Batch {
    fn new(gl: &Gl, data: Vec<f32>) -> Result<Self> {
        let buffer = gl.create_buffer().ok_or("buffer")?;
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&buffer));
        gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &Float32Array::from(data.as_slice()), Gl::STATIC_DRAW);
        Ok(Self { gl: gl.clone(), buffer, count: (data.len() / 6) as i32 })
    }
    fn draw(&self) {
        self.gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&self.buffer));
        for (i, n, off) in [(0, 3, 0), (1, 2, 12), (2, 1, 20)] {
            self.gl.enable_vertex_attrib_array(i);
            self.gl.vertex_attrib_pointer_with_i32(i, n, Gl::FLOAT, false, 24, off);
        }
        self.gl.draw_arrays(Gl::TRIANGLES, 0, self.count);
    }
}
impl Drop for Batch {
    fn drop(&mut self) {
        self.gl.delete_buffer(Some(&self.buffer))
    }
}
struct Tile {
    image: HtmlImageElement,
    texture: Option<WebGlTexture>,
    mesh: Batch,
}
impl Drop for Tile {
    fn drop(&mut self) {
        self.mesh.gl.delete_texture(self.texture.as_ref())
    }
}
struct Program(Gl, WebGlProgram);
impl Drop for Program {
    fn drop(&mut self) {
        self.0.delete_program(Some(&self.1))
    }
}
impl Program {
    fn new(gl: &Gl) -> Result<Self> {
        let p = Self(gl.clone(), gl.create_program().ok_or("program")?);
        for (kind, source) in [(Gl::VERTEX_SHADER, include_str!("vertex.glsl")), (Gl::FRAGMENT_SHADER, include_str!("fragment.glsl"))] {
            let s = gl.create_shader(kind).ok_or("shader")?;
            gl.shader_source(&s, source);
            gl.compile_shader(&s);
            let ok = gl.get_shader_parameter(&s, Gl::COMPILE_STATUS).as_bool() == Some(true);
            if ok {
                gl.attach_shader(&p.1, &s)
            }
            gl.delete_shader(Some(&s));
            if !ok {
                return Err("flight shader".into());
            }
        }
        gl.link_program(&p.1);
        if gl.get_program_parameter(&p.1, Gl::LINK_STATUS).as_bool() != Some(true) {
            return Err("flight program".into());
        }
        gl.use_program(Some(&p.1));
        Ok(p)
    }
}
pub struct Scene {
    canvas: HtmlCanvasElement,
    gl: Gl,
    _program: Program,
    u: HashMap<&'static str, WebGlUniformLocation>,
    ground: Ground,
    field: Field,
    tiles: Vec<Tile>,
    city: Vec<Batch>,
    built: usize,
    bowl: Option<Batch>,
    pub reduced: bool,
}
impl Scene {
    pub fn context(canvas: &HtmlCanvasElement) -> Result<Gl> {
        Ok(canvas.get_context("webgl2")?.ok_or("WebGL2")?.dyn_into()?)
    }
    pub fn image(file: &str) -> Result<HtmlImageElement> {
        let image = HtmlImageElement::new()?;
        image.set_src(&format!("./stadiums/{file}.webp"));
        Ok(image)
    }
    pub fn new(canvas: HtmlCanvasElement, gl: Gl, mut g: Ground, base: [HtmlImageElement; 2], home: [f32; 3], away: [f32; 3], id: &str) -> Result<Self> {
        let p = Program::new(&gl)?;
        let mut u = HashMap::new();
        for key in ["vp", "rays", "eye", "home", "away", "field", "pass", "progress", "opacity"] {
            u.insert(key, gl.get_uniform_location(&p.1, key).ok_or("uniform")?);
        }
        let field = Field::new(&g, id);
        field.clear(&mut g);
        gl.uniform2f(u.get("field"), field.length as f32, field.width as f32);
        gl.uniform3fv_with_f32_array(u.get("home"), &home);
        gl.uniform3fv_with_f32_array(u.get("away"), &away);
        gl.enable(Gl::BLEND);
        gl.blend_func(Gl::SRC_ALPHA, Gl::ONE_MINUS_SRC_ALPHA);
        let mut scene = Self {
            canvas,
            gl,
            _program: p,
            u,
            ground: g,
            field,
            tiles: Vec::new(),
            city: Vec::new(),
            built: 0,
            bowl: None,
            reduced: false,
        };
        for image in base {
            scene.add_tile(image)?;
        }
        Ok(scene)
    }
    fn add_tile(&mut self, image: HtmlImageElement) -> Result<()> {
        self.tiles.push(Tile { mesh: Batch::new(&self.gl, mesh::patch(&self.ground, self.tiles.len()))?, image, texture: None });
        Ok(())
    }
    pub fn ready(&mut self, id: &str) -> Result<(bool, bool)> {
        let gl = &self.gl;
        for tile in &mut self.tiles {
            if tile.texture.is_some() || !tile.image.complete() {
                continue;
            }
            if tile.image.natural_width() == 0 {
                return Err("image".into());
            }
            tile.texture = Some(gl.create_texture().ok_or("texture")?);
            gl.bind_texture(Gl::TEXTURE_2D, tile.texture.as_ref());
            gl.tex_image_2d_with_u32_and_u32_and_html_image_element(
                Gl::TEXTURE_2D,
                0,
                Gl::RGBA as i32,
                Gl::RGBA,
                Gl::UNSIGNED_BYTE,
                &tile.image,
            )?;
            for axis in [Gl::TEXTURE_WRAP_S, Gl::TEXTURE_WRAP_T] {
                gl.tex_parameteri(Gl::TEXTURE_2D, axis, Gl::CLAMP_TO_EDGE as i32)
            }
            gl.generate_mipmap(Gl::TEXTURE_2D);
            gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MIN_FILTER, Gl::LINEAR_MIPMAP_LINEAR as i32);
        }
        let coarse = self.tiles[..2].iter().all(|t| t.texture.is_some());
        if coarse && self.tiles.len() == 2 {
            for level in ["far", "city", "near"] {
                self.add_tile(Self::image(&format!("{id}-{level}"))?)?
            }
        }
        Ok((coarse, coarse && self.tiles.iter().all(|t| t.texture.is_some())))
    }
    pub fn draw(&mut self, t: f64, id: &str) -> Result<()> {
        let gl = &self.gl;
        if gl.is_context_lost() {
            return Err("context lost".into());
        }
        let (w, h) = (self.canvas.client_width().max(1), self.canvas.client_height().max(1));
        let cap = if w < 700 { 1.5 } else { 2. };
        let dpr = web_sys::window().ok_or("window")?.device_pixel_ratio().min(cap) * if self.reduced { 0.7 } else { 1. };
        let (w, h) = ((w as f64 * dpr) as u32, (h as f64 * dpr) as u32);
        if w != self.canvas.width() || h != self.canvas.height() {
            self.canvas.set_width(w);
            self.canvas.set_height(h)
        }
        gl.viewport(0, 0, w as i32, h as i32);
        let c = camera(&self.field, t);
        gl.uniform_matrix4fv_with_f32_array(self.u.get("vp"), false, &matrix(&c, w as f64 / h as f64));
        gl.uniform3fv_with_f32_array(self.u.get("eye"), &c.eye.map(|v| v as f32));
        let tangent = (std::f64::consts::PI * 0.18).tan();
        let rays = [c.right.map(|v| v * tangent * w as f64 / h as f64), c.up.map(|v| v * tangent), c.forward];
        let rays: [f32; 9] = std::array::from_fn(|i| rays[i / 3][i % 3] as f32);
        gl.uniform_matrix3fv_with_f32_array(self.u.get("rays"), false, &rays);
        gl.uniform1f(self.u.get("progress"), t as f32);
        let pass = |n| gl.uniform1i(self.u.get("pass"), n);
        let opacity = |a: f64| gl.uniform1f(self.u.get("opacity"), a as f32);
        gl.clear(Gl::DEPTH_BUFFER_BIT);
        gl.disable(Gl::DEPTH_TEST);
        pass(0);
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);
        pass(1);
        let z = c.eye[2];
        for (i, tile) in self.tiles.iter().enumerate() {
            let start = [1e10, 7e6, 410000., 100000., 23000.][i];
            let a = smooth((start - z) / (start * 0.79));
            if tile.texture.is_some() && a > 0. {
                opacity(a);
                gl.bind_texture(Gl::TEXTURE_2D, tile.texture.as_ref());
                tile.mesh.draw();
            }
        }
        if z > 3100. {
            pass(3);
            opacity(smooth((z - 3100.) / 2600.));
            // Europe has a much finer mesh than the globe at cloud altitude.
            self.tiles[if z < 180000. { 1 } else { 0 }].mesh.draw();
        }
        // Spread uploads over the descent. A still requested at pitch level needs them immediately.
        if self.bowl.is_none() {
            self.bowl = Some(Batch::new(gl, stadium::build(&self.ground, &self.field, id))?);
            self.city.push(Batch::new(gl, mesh::roads(&self.ground))?);
        }
        while self.built < self.ground.buildings.len() {
            let end = (self.built + 64).min(self.ground.buildings.len());
            self.city.push(Batch::new(gl, mesh::buildings(&self.ground.buildings[self.built..end], self.built))?);
            self.built = end;
            if z >= 5000. {
                break;
            }
        }
        if z < 5000. {
            gl.enable(Gl::DEPTH_TEST);
            pass(2);
            opacity(smooth((5000. - z) / 2500.));
            for batch in &self.city {
                batch.draw()
            }
            if let Some(batch) = &self.bowl {
                batch.draw()
            }
        }
        Ok(())
    }
}
