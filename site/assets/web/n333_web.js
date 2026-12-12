/**
 * One thing the node asks of the page: `open` a WebSocket for connection
 * `conn` to the gateway of `addr`, `send` bytes on it, `close` it, or `log`.
 */
export class Ask {
    static __wrap(ptr) {
        const obj = Object.create(Ask.prototype);
        obj.__wbg_ptr = ptr;
        AskFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        AskFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_ask_free(ptr, 0);
    }
    /**
     * The bytes (`send`).
     * @returns {Uint8Array}
     */
    get bytes() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.__wbg_get_ask_bytes(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU8FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 1, 1);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The connection.
     * @returns {number}
     */
    get conn() {
        const ret = wasm.__wbg_get_ask_conn(this.__wbg_ptr);
        return ret;
    }
    /**
     * `open`, `send`, `close` or `log`.
     * @returns {string}
     */
    get kind() {
        let deferred1_0;
        let deferred1_1;
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.__wbg_get_ask_kind(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            deferred1_0 = r0;
            deferred1_1 = r1;
            return getStringFromWasm0(r0, r1);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
            wasm.__wbindgen_export3(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * Where to (`open`) or the line (`log`).
     * @returns {string}
     */
    get text() {
        let deferred1_0;
        let deferred1_1;
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.__wbg_get_ask_text(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            deferred1_0 = r0;
            deferred1_1 = r1;
            return getStringFromWasm0(r0, r1);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
            wasm.__wbindgen_export3(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * The bytes (`send`).
     * @param {Uint8Array} arg0
     */
    set bytes(arg0) {
        const ptr0 = passArray8ToWasm0(arg0, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.__wbg_set_ask_bytes(this.__wbg_ptr, ptr0, len0);
    }
    /**
     * The connection.
     * @param {number} arg0
     */
    set conn(arg0) {
        wasm.__wbg_set_ask_conn(this.__wbg_ptr, arg0);
    }
    /**
     * `open`, `send`, `close` or `log`.
     * @param {string} arg0
     */
    set kind(arg0) {
        const ptr0 = passStringToWasm0(arg0, wasm.__wbindgen_export, wasm.__wbindgen_export2);
        const len0 = WASM_VECTOR_LEN;
        wasm.__wbg_set_ask_kind(this.__wbg_ptr, ptr0, len0);
    }
    /**
     * Where to (`open`) or the line (`log`).
     * @param {string} arg0
     */
    set text(arg0) {
        const ptr0 = passStringToWasm0(arg0, wasm.__wbindgen_export, wasm.__wbindgen_export2);
        const len0 = WASM_VECTOR_LEN;
        wasm.__wbg_set_ask_text(this.__wbg_ptr, ptr0, len0);
    }
}
if (Symbol.dispose) Ask.prototype[Symbol.dispose] = Ask.prototype.free;

/**
 * The node of this tab.
 */
export class Tab {
    static __wrap(ptr) {
        const obj = Object.create(Tab.prototype);
        obj.__wbg_ptr = ptr;
        TabFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        TabFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_tab_free(ptr, 0);
    }
    /**
     * The backup, to write down or type into a program.
     * @returns {string}
     */
    backup() {
        let deferred1_0;
        let deferred1_1;
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.tab_backup(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            deferred1_0 = r0;
            deferred1_1 = r1;
            return getStringFromWasm0(r0, r1);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
            wasm.__wbindgen_export3(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * A new identity on the network of `genesis` (epochs of `net` seconds)
     * reaching it through `gateways` (each `identity@ip:port`), at `now_ms`.
     *
     * # Errors
     * When a gateway or the genesis does not read, or the identity cannot be made.
     * @param {number} net
     * @param {string} genesis
     * @param {string[]} gateways
     * @param {number} now_ms
     * @returns {Tab}
     */
    static create(net, genesis, gateways, now_ms) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            const ptr0 = passStringToWasm0(genesis, wasm.__wbindgen_export, wasm.__wbindgen_export2);
            const len0 = WASM_VECTOR_LEN;
            const ptr1 = passArrayJsValueToWasm0(gateways, wasm.__wbindgen_export);
            const len1 = WASM_VECTOR_LEN;
            wasm.tab_create(retptr, net, ptr0, len0, ptr1, len1, now_ms);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return Tab.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Bytes came on `conn`.
     * @param {number} conn
     * @param {Uint8Array} bytes
     */
    data(conn, bytes) {
        const ptr0 = passArray8ToWasm0(bytes, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.tab_data(this.__wbg_ptr, conn, ptr0, len0);
    }
    /**
     * The WebSocket of `conn` failed or closed.
     * @param {number} conn
     */
    failed(conn) {
        wasm.tab_failed(this.__wbg_ptr, conn);
    }
    /**
     * The identity's name.
     * @returns {string}
     */
    identity() {
        let deferred1_0;
        let deferred1_1;
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.tab_identity(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            deferred1_0 = r0;
            deferred1_1 = r1;
            return getStringFromWasm0(r0, r1);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
            wasm.__wbindgen_export3(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * The journal, to keep whole.
     * @returns {Uint8Array}
     */
    journal() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.tab_journal(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU8FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 1, 1);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * What to keep besides the journal.
     * @returns {Uint8Array}
     */
    kept() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.tab_kept(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU8FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 1, 1);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The next thing the node asks of the page, if any.
     * @returns {Ask | undefined}
     */
    next() {
        const ret = wasm.tab_next(this.__wbg_ptr);
        return ret === 0 ? undefined : Ask.__wrap(ret);
    }
    /**
     * The tab's node again from what it kept.
     *
     * # Errors
     * When what it kept does not read.
     * @param {Uint8Array} kept
     * @param {Uint8Array} journal
     * @param {string[]} gateways
     * @param {number} now_ms
     * @returns {Tab}
     */
    static open(kept, journal, gateways, now_ms) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            const ptr0 = passArray8ToWasm0(kept, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            const ptr1 = passArray8ToWasm0(journal, wasm.__wbindgen_export);
            const len1 = WASM_VECTOR_LEN;
            const ptr2 = passArrayJsValueToWasm0(gateways, wasm.__wbindgen_export);
            const len2 = WASM_VECTOR_LEN;
            wasm.tab_open(retptr, ptr0, len0, ptr1, len1, ptr2, len2, now_ms);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return Tab.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The WebSocket of `conn` opened.
     * @param {number} conn
     */
    opened(conn) {
        wasm.tab_opened(this.__wbg_ptr, conn);
    }
    /**
     * The clock moved on.
     * @param {number} now_ms
     */
    tick(now_ms) {
        wasm.tab_tick(this.__wbg_ptr, now_ms);
    }
    /**
     * What the page shows.
     * @returns {View}
     */
    view() {
        const ret = wasm.tab_view(this.__wbg_ptr);
        return View.__wrap(ret);
    }
    /**
     * What was sent on `conn` is on its way.
     * @param {number} conn
     */
    written(conn) {
        wasm.tab_written(this.__wbg_ptr, conn);
    }
}
if (Symbol.dispose) Tab.prototype[Symbol.dispose] = Tab.prototype.free;

/**
 * What the page shows of the node.
 */
export class View {
    static __wrap(ptr) {
        const obj = Object.create(View.prototype);
        obj.__wbg_ptr = ptr;
        ViewFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        ViewFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_view_free(ptr, 0);
    }
    /**
     * Epochs it was not.
     * @returns {number}
     */
    get absent() {
        const ret = wasm.__wbg_get_view_absent(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * Identities in standing.
     * @returns {number}
     */
    get believers() {
        const ret = wasm.__wbg_get_view_believers(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * The current epoch.
     * @returns {number}
     */
    get epoch() {
        const ret = wasm.__wbg_get_view_epoch(this.__wbg_ptr);
        return ret;
    }
    /**
     * Whether this node has the network's 333.txt (it takes part fully).
     * @returns {boolean}
     */
    get file() {
        const ret = wasm.__wbg_get_view_file(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * Seconds into it.
     * @returns {number}
     */
    get into() {
        const ret = wasm.__wbg_get_view_into(this.__wbg_ptr);
        return ret;
    }
    /**
     * Its length in seconds.
     * @returns {number}
     */
    get length() {
        const ret = wasm.__wbg_get_view_length(this.__wbg_ptr);
        return ret;
    }
    /**
     * Gateways in touch.
     * @returns {number}
     */
    get neighbours() {
        const ret = wasm.__wbg_get_view_neighbours(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * Whether it was counted present this epoch.
     * @returns {boolean}
     */
    get now() {
        const ret = wasm.__wbg_get_view_now(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * Identities counted present this epoch.
     * @returns {number}
     */
    get praying() {
        const ret = wasm.__wbg_get_view_praying(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * Epochs this identity was counted present, of those seen.
     * @returns {number}
     */
    get present() {
        const ret = wasm.__wbg_get_view_present(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * Whether it is a believer (two thirds of the last 333 epochs).
     * @returns {boolean}
     */
    get standing() {
        const ret = wasm.__wbg_get_view_standing(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * Identities watched.
     * @returns {number}
     */
    get watched() {
        const ret = wasm.__wbg_get_view_watched(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * Epochs it was not.
     * @param {number} arg0
     */
    set absent(arg0) {
        wasm.__wbg_set_view_absent(this.__wbg_ptr, arg0);
    }
    /**
     * Identities in standing.
     * @param {number} arg0
     */
    set believers(arg0) {
        wasm.__wbg_set_view_believers(this.__wbg_ptr, arg0);
    }
    /**
     * The current epoch.
     * @param {number} arg0
     */
    set epoch(arg0) {
        wasm.__wbg_set_view_epoch(this.__wbg_ptr, arg0);
    }
    /**
     * Whether this node has the network's 333.txt (it takes part fully).
     * @param {boolean} arg0
     */
    set file(arg0) {
        wasm.__wbg_set_view_file(this.__wbg_ptr, arg0);
    }
    /**
     * Seconds into it.
     * @param {number} arg0
     */
    set into(arg0) {
        wasm.__wbg_set_view_into(this.__wbg_ptr, arg0);
    }
    /**
     * Its length in seconds.
     * @param {number} arg0
     */
    set length(arg0) {
        wasm.__wbg_set_view_length(this.__wbg_ptr, arg0);
    }
    /**
     * Gateways in touch.
     * @param {number} arg0
     */
    set neighbours(arg0) {
        wasm.__wbg_set_view_neighbours(this.__wbg_ptr, arg0);
    }
    /**
     * Whether it was counted present this epoch.
     * @param {boolean} arg0
     */
    set now(arg0) {
        wasm.__wbg_set_view_now(this.__wbg_ptr, arg0);
    }
    /**
     * Identities counted present this epoch.
     * @param {number} arg0
     */
    set praying(arg0) {
        wasm.__wbg_set_view_praying(this.__wbg_ptr, arg0);
    }
    /**
     * Epochs this identity was counted present, of those seen.
     * @param {number} arg0
     */
    set present(arg0) {
        wasm.__wbg_set_view_present(this.__wbg_ptr, arg0);
    }
    /**
     * Whether it is a believer (two thirds of the last 333 epochs).
     * @param {boolean} arg0
     */
    set standing(arg0) {
        wasm.__wbg_set_view_standing(this.__wbg_ptr, arg0);
    }
    /**
     * Identities watched.
     * @param {number} arg0
     */
    set watched(arg0) {
        wasm.__wbg_set_view_watched(this.__wbg_ptr, arg0);
    }
}
if (Symbol.dispose) View.prototype[Symbol.dispose] = View.prototype.free;

/**
 * A Worker's kit: a new identity's `kit.json` and `kit.bin`, and its backup.
 */
export class WorkerKit {
    static __wrap(ptr) {
        const obj = Object.create(WorkerKit.prototype);
        obj.__wbg_ptr = ptr;
        WorkerKitFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WorkerKitFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_workerkit_free(ptr, 0);
    }
    /**
     * The backup, to write down: the Worker never holds it.
     * @returns {string}
     */
    get backup() {
        let deferred1_0;
        let deferred1_1;
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.__wbg_get_workerkit_backup(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            deferred1_0 = r0;
            deferred1_1 = r1;
            return getStringFromWasm0(r0, r1);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
            wasm.__wbindgen_export3(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * `kit.bin`.
     * @returns {Uint8Array}
     */
    get bin() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.__wbg_get_workerkit_bin(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU8FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 1, 1);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The identity's name.
     * @returns {string}
     */
    get identity() {
        let deferred1_0;
        let deferred1_1;
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.__wbg_get_workerkit_identity(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            deferred1_0 = r0;
            deferred1_1 = r1;
            return getStringFromWasm0(r0, r1);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
            wasm.__wbindgen_export3(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * `kit.json`.
     * @returns {string}
     */
    get json() {
        let deferred1_0;
        let deferred1_1;
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.__wbg_get_workerkit_json(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            deferred1_0 = r0;
            deferred1_1 = r1;
            return getStringFromWasm0(r0, r1);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
            wasm.__wbindgen_export3(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * The backup, to write down: the Worker never holds it.
     * @param {string} arg0
     */
    set backup(arg0) {
        const ptr0 = passStringToWasm0(arg0, wasm.__wbindgen_export, wasm.__wbindgen_export2);
        const len0 = WASM_VECTOR_LEN;
        wasm.__wbg_set_workerkit_backup(this.__wbg_ptr, ptr0, len0);
    }
    /**
     * `kit.bin`.
     * @param {Uint8Array} arg0
     */
    set bin(arg0) {
        const ptr0 = passArray8ToWasm0(arg0, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.__wbg_set_workerkit_bin(this.__wbg_ptr, ptr0, len0);
    }
    /**
     * The identity's name.
     * @param {string} arg0
     */
    set identity(arg0) {
        const ptr0 = passStringToWasm0(arg0, wasm.__wbindgen_export, wasm.__wbindgen_export2);
        const len0 = WASM_VECTOR_LEN;
        wasm.__wbg_set_workerkit_identity(this.__wbg_ptr, ptr0, len0);
    }
    /**
     * `kit.json`.
     * @param {string} arg0
     */
    set json(arg0) {
        const ptr0 = passStringToWasm0(arg0, wasm.__wbindgen_export, wasm.__wbindgen_export2);
        const len0 = WASM_VECTOR_LEN;
        wasm.__wbg_set_workerkit_json(this.__wbg_ptr, ptr0, len0);
    }
}
if (Symbol.dispose) WorkerKit.prototype[Symbol.dispose] = WorkerKit.prototype.free;

/**
 * What a gateway's address answers (`identity@ip:port`) reads as one.
 * @param {string} text
 * @returns {boolean}
 */
export function isGateway(text) {
    const ptr0 = passStringToWasm0(text, wasm.__wbindgen_export, wasm.__wbindgen_export2);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.isGateway(ptr0, len0);
    return ret !== 0;
}

/**
 * Makes a new identity and its Worker's kit for `count` epochs from `now_ms`,
 * praying to `contacts` (`ip:port`).
 *
 * # Errors
 * When the genesis does not read or the identity cannot be made.
 * @param {number} net
 * @param {string} genesis
 * @param {string[]} contacts
 * @param {number} now_ms
 * @param {number} count
 * @returns {WorkerKit}
 */
export function makeKit(net, genesis, contacts, now_ms, count) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        const ptr0 = passStringToWasm0(genesis, wasm.__wbindgen_export, wasm.__wbindgen_export2);
        const len0 = WASM_VECTOR_LEN;
        const ptr1 = passArrayJsValueToWasm0(contacts, wasm.__wbindgen_export);
        const len1 = WASM_VECTOR_LEN;
        wasm.makeKit(retptr, net, ptr0, len0, ptr1, len1, now_ms, count);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        if (r2) {
            throw takeObject(r1);
        }
        return WorkerKit.__wrap(r0);
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}
function __wbg_get_imports() {
    const import0 = {
        __proto__: null,
        __wbg_Error_30c8987f7c2ed4e2: function(arg0, arg1) {
            const ret = Error(getStringFromWasm0(arg0, arg1));
            return addHeapObject(ret);
        },
        __wbg___wbindgen_string_get_0380ccaa2f57f0d9: function(arg0, arg1) {
            const obj = getObject(arg1);
            const ret = typeof(obj) === 'string' ? obj : undefined;
            var ptr1 = isLikeNone(ret) ? 0 : passStringToWasm0(ret, wasm.__wbindgen_export, wasm.__wbindgen_export2);
            var len1 = WASM_VECTOR_LEN;
            getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
            getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
        },
        __wbg___wbindgen_throw_41e9ee4f547fc59a: function(arg0, arg1) {
            throw new Error(getStringFromWasm0(arg0, arg1));
        },
        __wbg_getRandomValues_37a731cfeae622d1: function(arg0, arg1) {
            crypto.getRandomValues(getArrayU8FromWasm0(arg0, arg1));
        },
        __wbindgen_object_drop_ref: function(arg0) {
            takeObject(arg0);
        },
    };
    return {
        __proto__: null,
        "./n333_web_bg.js": import0,
    };
}

const AskFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_ask_free(ptr, 1));
const TabFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_tab_free(ptr, 1));
const ViewFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_view_free(ptr, 1));
const WorkerKitFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_workerkit_free(ptr, 1));

function addHeapObject(obj) {
    if (heap_next === heap.length) heap.push(heap.length + 1);
    const idx = heap_next;
    heap_next = heap[idx];

    heap[idx] = obj;
    return idx;
}

function dropObject(idx) {
    if (idx < 1028) return;
    heap[idx] = heap_next;
    heap_next = idx;
}

function getArrayU8FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getUint8ArrayMemory0().subarray(ptr / 1, ptr / 1 + len);
}

let cachedDataViewMemory0 = null;
function getDataViewMemory0() {
    if (cachedDataViewMemory0 === null || cachedDataViewMemory0.buffer.detached === true || (cachedDataViewMemory0.buffer.detached === undefined && cachedDataViewMemory0.buffer !== wasm.memory.buffer)) {
        cachedDataViewMemory0 = new DataView(wasm.memory.buffer);
    }
    return cachedDataViewMemory0;
}

function getStringFromWasm0(ptr, len) {
    return decodeText(ptr >>> 0, len);
}

let cachedUint8ArrayMemory0 = null;
function getUint8ArrayMemory0() {
    if (cachedUint8ArrayMemory0 === null || cachedUint8ArrayMemory0.byteLength === 0) {
        cachedUint8ArrayMemory0 = new Uint8Array(wasm.memory.buffer);
    }
    return cachedUint8ArrayMemory0;
}

function getObject(idx) { return heap[idx]; }

let heap = new Array(1024).fill(undefined);
heap.push(undefined, null, true, false);

let heap_next = heap.length;

function isLikeNone(x) {
    return x === undefined || x === null;
}

function passArray8ToWasm0(arg, malloc) {
    const ptr = malloc(arg.length * 1, 1) >>> 0;
    getUint8ArrayMemory0().set(arg, ptr / 1);
    WASM_VECTOR_LEN = arg.length;
    return ptr;
}

function passArrayJsValueToWasm0(array, malloc) {
    const ptr = malloc(array.length * 4, 4) >>> 0;
    const mem = getDataViewMemory0();
    for (let i = 0; i < array.length; i++) {
        mem.setUint32(ptr + 4 * i, addHeapObject(array[i]), true);
    }
    WASM_VECTOR_LEN = array.length;
    return ptr;
}

function passStringToWasm0(arg, malloc, realloc) {
    if (realloc === undefined) {
        const buf = cachedTextEncoder.encode(arg);
        const ptr = malloc(buf.length, 1) >>> 0;
        getUint8ArrayMemory0().subarray(ptr, ptr + buf.length).set(buf);
        WASM_VECTOR_LEN = buf.length;
        return ptr;
    }

    let len = arg.length;
    let ptr = malloc(len, 1) >>> 0;

    const mem = getUint8ArrayMemory0();

    let offset = 0;

    for (; offset < len; offset++) {
        const code = arg.charCodeAt(offset);
        if (code > 0x7F) break;
        mem[ptr + offset] = code;
    }
    if (offset !== len) {
        if (offset !== 0) {
            arg = arg.slice(offset);
        }
        ptr = realloc(ptr, len, len = offset + arg.length * 3, 1) >>> 0;
        const view = getUint8ArrayMemory0().subarray(ptr + offset, ptr + len);
        const ret = cachedTextEncoder.encodeInto(arg, view);

        offset += ret.written;
        ptr = realloc(ptr, len, offset, 1) >>> 0;
    }

    WASM_VECTOR_LEN = offset;
    return ptr;
}

function takeObject(idx) {
    const ret = getObject(idx);
    dropObject(idx);
    return ret;
}

let cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true, fatal: true });
cachedTextDecoder.decode();
const MAX_SAFARI_DECODE_BYTES = 2146435072;
let numBytesDecoded = 0;
function decodeText(ptr, len) {
    numBytesDecoded += len;
    if (numBytesDecoded >= MAX_SAFARI_DECODE_BYTES) {
        cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true, fatal: true });
        cachedTextDecoder.decode();
        numBytesDecoded = len;
    }
    return cachedTextDecoder.decode(getUint8ArrayMemory0().subarray(ptr, ptr + len));
}

const cachedTextEncoder = new TextEncoder();

if (!('encodeInto' in cachedTextEncoder)) {
    cachedTextEncoder.encodeInto = function (arg, view) {
        const buf = cachedTextEncoder.encode(arg);
        view.set(buf);
        return {
            read: arg.length,
            written: buf.length
        };
    };
}

let WASM_VECTOR_LEN = 0;

let wasmModule, wasmInstance, wasm;
function __wbg_finalize_init(instance, module) {
    wasmInstance = instance;
    wasm = instance.exports;
    wasmModule = module;
    cachedDataViewMemory0 = null;
    cachedUint8ArrayMemory0 = null;
    return wasm;
}

async function __wbg_load(module, imports) {
    if (typeof Response === 'function' && module instanceof Response) {
        if (!module.ok) {
            throw new Error(`failed to fetch Wasm: ${module.status} ${module.statusText} fetching '${module.url}'`);
        }

        if (typeof WebAssembly.instantiateStreaming === 'function') {
            try {
                return await WebAssembly.instantiateStreaming(module, imports);
            } catch (e) {
                const validResponse = expectedResponseType(module.type);

                if (validResponse && module.headers.get('Content-Type') !== 'application/wasm') {
                    console.warn("`WebAssembly.instantiateStreaming` failed because your server does not serve Wasm with `application/wasm` MIME type. Falling back to `WebAssembly.instantiate` which is slower. Original error:\n", e);

                } else { throw e; }
            }
        }

        const bytes = await module.arrayBuffer();
        return await WebAssembly.instantiate(bytes, imports);
    } else {
        const instance = await WebAssembly.instantiate(module, imports);

        if (instance instanceof WebAssembly.Instance) {
            return { instance, module };
        } else {
            return instance;
        }
    }

    function expectedResponseType(type) {
        switch (type) {
            case 'basic': case 'cors': case 'default': return true;
        }
        return false;
    }
}

function initSync(module) {
    if (wasm !== undefined) return wasm;


    if (module !== undefined) {
        if (Object.getPrototypeOf(module) === Object.prototype) {
            ({module} = module)
        } else {
            console.warn('using deprecated parameters for `initSync()`; pass a single object instead')
        }
    }

    const imports = __wbg_get_imports();
    if (!(module instanceof WebAssembly.Module)) {
        module = new WebAssembly.Module(module);
    }
    const instance = new WebAssembly.Instance(module, imports);
    return __wbg_finalize_init(instance, module);
}

async function __wbg_init(module_or_path) {
    if (wasm !== undefined) return wasm;


    if (module_or_path !== undefined) {
        if (Object.getPrototypeOf(module_or_path) === Object.prototype) {
            ({module_or_path} = module_or_path)
        } else {
            console.warn('using deprecated parameters for the initialization function; pass a single object instead')
        }
    }

    if (module_or_path === undefined) {
        module_or_path = new URL('n333_web_bg.wasm', import.meta.url);
    }
    const imports = __wbg_get_imports();

    if (typeof module_or_path === 'string' || (typeof Request === 'function' && module_or_path instanceof Request) || (typeof URL === 'function' && module_or_path instanceof URL)) {
        module_or_path = fetch(module_or_path);
    }

    const { instance, module } = await __wbg_load(await module_or_path, imports);

    return __wbg_finalize_init(instance, module);
}

export { initSync, __wbg_init as default };
