// MIT License
//
// Copyright (c) 2024 Missing Deadlines (Benjamin Wrensch)
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in
// all copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

// Troy Sobotka's AgX design. Sixth-order contrast fit from Benjamin Wrensch,
// https://iolite-engine.com/blog_posts/minimal_agx_implementation
// Input primaries, EV range and display dither follow Bevy 0.20.1.
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

@group(0) @binding(0) var scene: texture_2d<f32>;

fn contrast(x: vec3<f32>) -> vec3<f32> {
    let a = 15.5 * x - 40.14;
    let b = (a * x + 31.96) * x - 6.868;
    let c = (b * x + 0.4298) * x + 0.1191;
    return saturate(c * x - 0.00232);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let hdr = textureLoad(scene, vec2<i32>(in.position.xy), 0);
    // The scene composite already applied Afterglow EV and its +0.35 stop lift.
    let rgb = max(hdr.rgb, vec3(0.0));
    let inset = vec3(
        dot(rgb, vec3(0.84247906, 0.0784336, 0.07922375)),
        dot(rgb, vec3(0.04232824, 0.87846864, 0.07916613)),
        dot(rgb, vec3(0.04237565, 0.0784336, 0.87914297)),
    );
    // Clamp before log2 so black is finite. Middle gray is 0.18, range -10 to +6.5 EV.
    let stops = log2(max(inset / 0.18, vec3(1.0 / 1024.0)));
    let display = contrast(saturate((stops + 10.0) / 16.5));

    // Dither in display space, then return linear RGB to the HDR target.
    // Bevy's AgX path has no inverse matrix after the contrast curve.
    let phase = dot(in.position.xy, vec2(171.0, 231.0));
    let noise = fract(vec3(phase) / vec3(103.0, 71.0, 97.0)) - 0.5;
    let dithered = display + noise / 255.0;
    let linear = sign(dithered) * pow(abs(dithered), vec3(2.2));
    return vec4(linear, hdr.a);
}
