//! Same 14 × 14 plane, float displacement map and linear text sampling as the original footer.
use super::*;
use web_sys::{WebGl2RenderingContext as Gl, WebGlShader, WebGlUniformLocation};

const VERTEX: &str = r#"#version 300 es
layout(location=0) in vec4 vertex;
uniform vec2 scale;
out vec2 uv;
void main(){
    uv=vertex.zw;
    gl_Position=vec4(vertex.x*(scale.x*scale.y),vertex.y*2.0,0.0,1.0);
}"#;
const FRAGMENT: &str = r#"#version 300 es
precision highp float;
uniform highp sampler2D textMap;
uniform highp sampler2D offsets;
in vec2 uv;
out vec4 color;
void main(){
    vec2 off=texture(offsets,uv).rg;
    vec2 d=0.024*off;
    vec2 s=0.0055*off;
    float r=texture(textMap,uv-d-s).r;
    float g=texture(textMap,uv-d).g;
    float b=texture(textMap,uv-d+s).b;
    color=vec4(r,g,b,1.0);
}"#;

fn shader(gl: &Gl, kind: u32, src: &str) -> Outcome<WebGlShader> {
    let s = gl.create_shader(kind).ok_or("shader")?;
    gl.shader_source(&s, src);
    gl.compile_shader(&s);
    if gl.get_shader_parameter(&s, Gl::COMPILE_STATUS).as_bool() != Some(true) {
        return Err(gl.get_shader_info_log(&s).unwrap_or_default().into());
    }
    Ok(s)
}

pub(super) struct Renderer {
    gl: Gl,
    scale: WebGlUniformLocation,
}
impl Renderer {
    pub(super) fn new(canvas: &Canvas, src: &Canvas) -> Outcome<Self> {
        let options = js_sys::Object::new();
        js_sys::Reflect::set(&options, &"antialias".into(), &JsValue::TRUE)?;
        js_sys::Reflect::set(
            &options,
            &"powerPreference".into(),
            &"high-performance".into(),
        )?;
        let gl = canvas
            .get_context_with_context_options("webgl2", &options)?
            .ok_or("WebGL2")?
            .dyn_into::<Gl>()?;
        let program = gl.create_program().ok_or("program")?;
        for (kind, source) in [(Gl::VERTEX_SHADER, VERTEX), (Gl::FRAGMENT_SHADER, FRAGMENT)] {
            let s = shader(&gl, kind, source)?;
            gl.attach_shader(&program, &s);
            gl.delete_shader(Some(&s));
        }
        gl.link_program(&program);
        if gl
            .get_program_parameter(&program, Gl::LINK_STATUS)
            .as_bool()
            != Some(true)
        {
            return Err("link".into());
        }
        gl.use_program(Some(&program));
        let scale = gl.get_uniform_location(&program, "scale").ok_or("scale")?;
        let mut vertices = Vec::<f32>::new();
        let mut indices = Vec::<u16>::new();
        let step = 1. / (N - 1) as f64;
        for row in 0..N {
            for col in 0..N {
                let u = col as f64 * step;
                let v = row as f64 * step;
                vertices.extend([
                    (u - 0.5) as f32,
                    (0.5 - v) as f32,
                    u as f32,
                    (1. - v) as f32,
                ]);
                if row + 1 < N && col + 1 < N {
                    let a = (row * N + col) as u16;
                    let b = a + N as u16;
                    indices.extend([a, b, a + 1, b, b + 1, a + 1]);
                }
            }
        }
        for (target, data) in [
            (
                Gl::ARRAY_BUFFER,
                js_sys::Float32Array::from(&vertices[..]).into(),
            ),
            (
                Gl::ELEMENT_ARRAY_BUFFER,
                js_sys::Uint16Array::from(&indices[..]).into(),
            ),
        ] {
            gl.bind_buffer(target, Some(&gl.create_buffer().ok_or("buffer")?));
            gl.buffer_data_with_array_buffer_view(target, &data, Gl::STATIC_DRAW);
        }
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_with_i32(0, 4, Gl::FLOAT, false, 0, 0);
        for (unit, name, filter) in [(0, "textMap", Gl::LINEAR), (1, "offsets", Gl::NEAREST)] {
            gl.active_texture(Gl::TEXTURE0 + unit);
            gl.bind_texture(Gl::TEXTURE_2D, Some(&gl.create_texture().ok_or("texture")?));
            gl.uniform1i(
                gl.get_uniform_location(&program, name).as_ref(),
                unit as i32,
            );
            for (p, v) in [
                (Gl::TEXTURE_MAG_FILTER, filter),
                (Gl::TEXTURE_MIN_FILTER, filter),
                (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE),
                (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameteri(Gl::TEXTURE_2D, p, v as i32);
            }
            if unit == 0 {
                gl.pixel_storei(Gl::UNPACK_FLIP_Y_WEBGL, 1);
                gl.tex_image_2d_with_u32_and_u32_and_html_canvas_element(
                    Gl::TEXTURE_2D,
                    0,
                    Gl::RGBA as i32,
                    Gl::RGBA,
                    Gl::UNSIGNED_BYTE,
                    src,
                )?;
                gl.pixel_storei(Gl::UNPACK_FLIP_Y_WEBGL, 0);
            } else {
                gl.tex_storage_2d(Gl::TEXTURE_2D, 1, Gl::RG32F, N as i32, N as i32);
            }
        }
        Ok(Self { gl, scale })
    }
    pub(super) fn draw(&self, field: &Field, w: i32, h: i32) -> Outcome {
        let gl = &self.gl;
        gl.viewport(0, 0, w, h);
        let aspect = w as f64 / h as f64;
        gl.uniform2f(Some(&self.scale), aspect as f32, (2. / aspect) as f32);
        let data = js_sys::Float32Array::from(field.offset.as_flattened());
        gl.tex_sub_image_2d_with_i32_and_i32_and_u32_and_type_and_opt_array_buffer_view(
            Gl::TEXTURE_2D,
            0,
            0,
            0,
            N as i32,
            N as i32,
            Gl::RG,
            Gl::FLOAT,
            Some(&data),
        )?;
        gl.draw_elements_with_i32(
            Gl::TRIANGLES,
            (6 * (N - 1) * (N - 1)) as i32,
            Gl::UNSIGNED_SHORT,
            0,
        );
        Ok(())
    }
}
