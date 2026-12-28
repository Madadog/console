// The graphics card for carts' 3D, through WebGL 2. It draws into a picture of
// its own, the size of the cart's screen, which the console then takes back.
// host/src/card_gl.rs does the same on the desktop; keep the two alike. What is
// drawn, and when, is up to host/src/gfx/card.rs.

export class Card {
  /** The functions web/src/lib.rs needs; `buffer()` is the console's memory. */
  imports(buffer) {
    const bytes = (ptr, len) => new Uint8Array(buffer(), ptr, len);
    return {
      card_open: (ptr, len) => {
        this.about = JSON.parse(new TextDecoder().decode(bytes(ptr, len)));
        // What an earlier cart left. Whether there is a card shows on first use.
        this.empty();
        return typeof WebGL2RenderingContext === "undefined" ? 0 : 1;
      },
      card_show: (w, h, ptr) => this.show(w, h, bytes(ptr, w * h * 4)),
      card_take: (w, h, ptr) => this.take(w, h, bytes(ptr, w * h * 4)),
      card_clear_depth: () => {
        const gl = this.gl;
        gl.disable(gl.SCISSOR_TEST);
        gl.depthMask(true);
        gl.clear(gl.DEPTH_BUFFER_BIT);
      },
      card_mesh: (id, ptr, len) => {
        const gl = this.gl;
        if (!this.meshes.has(id)) this.meshes.set(id, gl.createBuffer());
        gl.bindBuffer(gl.ARRAY_BUFFER, this.meshes.get(id));
        gl.bufferData(gl.ARRAY_BUFFER, bytes(ptr, len), gl.DYNAMIC_DRAW);
      },
      card_image: (id, w, h, ptr) => {
        const gl = this.gl;
        if (!this.images.has(id)) this.images.set(id, gl.createTexture());
        gl.bindTexture(gl.TEXTURE_2D, this.images.get(id));
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, bytes(ptr, w * h * 4));
      },
      card_drop_mesh: (id) => {
        this.gl?.deleteBuffer(this.meshes.get(id) ?? null);
        this.meshes.delete(id);
        this.bound = null;
      },
      card_drop_image: (id) => {
        this.gl?.deleteTexture(this.images.get(id) ?? null);
        this.images.delete(id);
      },
      card_draw: (what, uniforms, copies, n) =>
        this.draw(
          new Int32Array(buffer(), what, 14),
          new Float32Array(buffer(), uniforms, this.about.uniforms * 4),
          bytes(copies, n * this.about.copyBytes),
          n,
        ),
    };
  }

  empty() {
    for (const b of this.meshes?.values() ?? []) this.gl?.deleteBuffer(b);
    for (const t of this.images?.values() ?? []) this.gl?.deleteTexture(t);
    this.meshes = new Map();
    this.images = new Map();
    /** The mesh the vertex pointers are set to. */
    this.bound = null;
  }

  /** Whether there is a card, looking for one the first time. */
  ready() {
    if (this.gl?.isContextLost()) {
      // Phones do this to pages in the background. What the console sent is
      // gone, so it draws this cart's 3D itself from here on. The next gets
      // a new card, if there is one.
      const sent = this.meshes.size + this.images.size;
      this.gl = null;
      this.empty();
      if (sent) return false;
    }
    if (this.gl) return true;
    try {
      this.open();
      return true;
    } catch (e) {
      console.warn("3D is drawn without the graphics card:", e.message);
      this.gl = null;
      return false;
    }
  }

  open() {
    const gl = document.createElement("canvas").getContext("webgl2", { alpha: false, antialias: false, depth: false, powerPreference: "high-performance" });
    if (!gl) throw new Error("no WebGL 2");
    const program = gl.createProgram();
    for (const [kind, code] of [[gl.VERTEX_SHADER, this.about.vertex], [gl.FRAGMENT_SHADER, this.about.fragment]]) {
      const shader = gl.createShader(kind);
      gl.shaderSource(shader, code);
      gl.compileShader(shader);
      gl.attachShader(program, shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(shader));
    }
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(program));
    gl.useProgram(program);
    this.gl = gl;
    this.uniforms = gl.getUniformLocation(program, "u");
    this.corner = this.about.corner.map(([name, ...part]) => [gl.getAttribLocation(program, name), ...part]);
    this.copies = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, this.copies);
    this.point(this.about.copy.map(([name, ...part]) => [gl.getAttribLocation(program, name), ...part]), this.about.copyBytes, 1);
    gl.bindFramebuffer(gl.FRAMEBUFFER, gl.createFramebuffer());
    this.size = null;
  }

  /** Says where the numbers for a corner, or a copy, are in the buffer bound now. */
  point(parts, stride, each) {
    const gl = this.gl;
    for (const [at, n, kind, share, offset] of parts) {
      gl.enableVertexAttribArray(at);
      gl.vertexAttribPointer(at, n, kind, share, stride, offset);
      gl.vertexAttribDivisor(at, each);
    }
  }

  resize(w, h) {
    const gl = this.gl;
    gl.deleteTexture(this.screen ?? null);
    gl.deleteRenderbuffer(this.depth ?? null);
    this.screen = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, this.screen);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA8, w, h);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, this.screen, 0);
    this.depth = gl.createRenderbuffer();
    gl.bindRenderbuffer(gl.RENDERBUFFER, this.depth);
    gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT24, w, h);
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, this.depth);
    gl.viewport(0, 0, w, h);
    this.size = [w, h];
    return gl.checkFramebufferStatus(gl.FRAMEBUFFER) === gl.FRAMEBUFFER_COMPLETE;
  }

  show(w, h, pixels) {
    if (!this.ready()) return 0;
    if ((this.size?.[0] !== w || this.size[1] !== h) && !this.resize(w, h)) return 0;
    const gl = this.gl;
    gl.bindTexture(gl.TEXTURE_2D, this.screen);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    return 1;
  }

  take(w, h, pixels) {
    const gl = this.gl;
    gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    return gl.isContextLost() ? 0 : 1;
  }

  draw([mesh, corners, image, linear, repeat, twoSided, turned, keep, heed, blend, x, y, w, h], uniforms, copies, n) {
    const gl = this.gl;
    if (this.bound !== mesh) {
      gl.bindBuffer(gl.ARRAY_BUFFER, this.meshes.get(mesh));
      this.point(this.corner, this.about.cornerBytes, 0);
      this.bound = mesh;
    }
    gl.bindBuffer(gl.ARRAY_BUFFER, this.copies);
    gl.bufferData(gl.ARRAY_BUFFER, copies, gl.STREAM_DRAW);
    gl.uniform4fv(this.uniforms, uniforms);
    // Never the screen, which can't be looked at while it's drawn on.
    gl.bindTexture(gl.TEXTURE_2D, this.images.get(image) ?? null);
    if (image) {
      const filter = linear ? gl.LINEAR : gl.NEAREST;
      const wrap = repeat ? gl.REPEAT : gl.CLAMP_TO_EDGE;
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, filter);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, filter);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, wrap);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, wrap);
    }
    gl.enable(gl.SCISSOR_TEST);
    gl.scissor(x, y, w, h);
    gl.enable(gl.DEPTH_TEST);
    gl.depthMask(!!keep);
    gl.depthFunc(heed ? gl.LESS : gl.ALWAYS);
    // The picture is upside down, which turns everything about.
    gl.frontFace(turned ? gl.CCW : gl.CW);
    if (twoSided) gl.disable(gl.CULL_FACE);
    else gl.enable(gl.CULL_FACE);
    gl.enable(gl.BLEND);
    // Replace, alpha, add, multiply: as host/src/gfx.rs numbers them.
    gl.blendFuncSeparate(...[
      [gl.ONE, gl.ZERO, gl.ONE, gl.ZERO],
      [gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ONE, gl.ONE_MINUS_SRC_ALPHA],
      [gl.SRC_ALPHA, gl.ONE, gl.ZERO, gl.ONE],
      [gl.DST_COLOR, gl.ZERO, gl.ZERO, gl.ONE],
    ][blend]);
    gl.drawArraysInstanced(gl.TRIANGLES, 0, corners, n);
  }
}
