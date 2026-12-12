// Um comando vale para uma única conexão. Nunca mantemos uma fila de envio.
export class Connection {
  constructor({ open = () => new WebSocket("wss://" + location.host + "/ws"), update, revoked }) {
    this.open = open;
    this.update = update;
    this.revoked = revoked;
    this.pending = new Map();
    this.delay = 1000;
  }

  stop() {
    clearTimeout(this.retry);
    clearTimeout(this.watch);
    const socket = this.socket;
    this.socket = null;
    socket?.close();
    this.ready = false;
    this.cover = "";
    for (const {reject, timer} of this.pending.values()) {
      clearTimeout(timer);
      reject(new Error("Conexão perdida. Confira o PC antes de tentar de novo."));
    }
    this.pending.clear();
    this.update(null);
  }

  connect(token) {
    this.stop();
    if (!token) return;
    const lost = code => {
      this.stop();
      if (code === 4001) return this.revoked();
      this.retry = setTimeout(() => this.connect(token), this.delay);
      this.delay = Math.min(30000, this.delay * 2);
    };
    let ws;
    try { ws = this.socket = this.open(); } catch { return lost(); }
    const heartbeat = () => {
      clearTimeout(this.watch);
      this.watch = setTimeout(() => lost(), 16000);
    };
    heartbeat();
    ws.onopen = () => {
      if (this.socket === ws) ws.send(JSON.stringify({token}));
    };
    ws.onclose = event => { if (this.socket === ws) lost(event.code); };
    ws.onmessage = event => {
      if (this.socket !== ws) return;
      heartbeat();
      let msg;
      try { msg = JSON.parse(event.data); } catch { return lost(); }
      const request = this.pending.get(msg.id);
      if (request) {
        this.pending.delete(msg.id);
        clearTimeout(request.timer);
      }
      if (msg.state) {
        const m = msg.state.media;
        if (m && m.cover === null) m.cover = this.cover;
        else this.cover = m?.cover || "";
        this.ready = true;
        this.delay = 1000;
        this.update(msg.state);
      }
      if (!request) return;
      if (msg.ok) request.resolve(msg.result);
      else request.reject(new Error(msg.error || "O PC recusou a ação."));
    };
  }

  async send(action, value = null) {
    if (!this.ready || !this.socket) throw new Error("PC desconectado.");
    if (this.pending.size) throw new Error("Aguarde a confirmação do último comando.");
    const id = crypto.randomUUID();
    this.socket.send(JSON.stringify({id, action, value}));
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.pending.delete(id);
        reject(new Error("Sem resposta. Confira o PC antes de tentar de novo."));
      }, 15000);
      this.pending.set(id, {resolve, reject, timer});
    });
  }
}
