const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");

function setup() {
    const dialogs = [];
    const headers = {};
    const redirects = [];
    const submit = {};
    const setupXHR = {
        open() {},
        setRequestHeader(key, value) { headers[key] = value; },
        send(body) { this.body = JSON.parse(body); }
    };
    const context = vm.createContext({
        URL, submit, setupXHR, serverName: {value: " Lab "},
        port: {value: "8200", defaultValue: "4000"},
        html: {getAttribute: () => "dark"}, enableFog: {checked: true},
        backgroundColor: {value: "#eeeeee"},
        window: {location: {href: "http://example.test:4000/", assign: url => redirects.push(url)}},
        Swal: {fire(options) {
            dialogs.push(options);
            return Promise.resolve({isConfirmed: true, value: "a".repeat(32)});
        }}
    });
    vm.runInContext(fs.readFileSync("assets/js/setup.js", "utf8"), context);
    return {context, submit, setupXHR, dialogs, headers, redirects};
}

test("setup sends the code separately and explains the new port", async () => {
    const {context, submit, setupXHR, dialogs, headers, redirects} = setup();
    await context.sendSetupRequest(submit);
    assert.equal(headers["X-Ward-Setup-Code"], "a".repeat(32));
    assert.equal(setupXHR.body.serverName, "Lab");
    assert.equal(setupXHR.body.port, 8200);
    setupXHR.status = 200;
    await setupXHR.onloadend();
    assert.match(dialogs.at(-1).title, /Restart/);
    assert.match(dialogs.at(-1).text, /http:\/\/example.test:8200/);
    assert.deepEqual(redirects, ["/"]);
});

test("setup distinguishes validation, authorization, storage and connection errors", async () => {
    for (const [status, title] of [[400, "Check your settings"], [403, "Invalid setup code"],
        [500, "Server error"], [0, "Connection failed"]]) {
        const {context, submit, setupXHR, dialogs, redirects} = setup();
        await context.sendSetupRequest(submit);
        setupXHR.status = status;
        await setupXHR.onloadend();
        assert.equal(dialogs.at(-1).title, title);
        assert.equal(submit.disabled, false);
        assert.equal(redirects.length, 0);
    }
});

test("setup validates before prompting for a code", async () => {
    const {context, submit, setupXHR, dialogs} = setup();
    context.serverName.value = "a".repeat(33);
    await context.sendSetupRequest(submit);
    assert.match(dialogs.at(-1).title, /server name/);
    context.serverName.value = "a".repeat(32);
    context.port.value = "0";
    await context.sendSetupRequest(submit);
    assert.match(dialogs.at(-1).title, /port/);
    assert.equal(setupXHR.body, undefined);
});
