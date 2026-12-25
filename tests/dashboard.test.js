const test = require("node:test");
const assert = require("node:assert/strict");
const vm = require("node:vm");
const fs = require("node:fs");

function dashboard() {
    const elements = new Map();
    const requests = {};
    let now = 0;
    const element = id => {
        if (!elements.has(id)) elements.set(id, {style: {}, getAttribute: () => "light"});
        return elements.get(id);
    };
    class Request {
        readyState = 0;
        open(method, path) {
            requests[path.split("/").pop()] = this;
            this.readyState = 1;
        }
        send() {}
        finish(status, response) {
            Object.assign(this, {status, response, readyState: 4});
            this.onloadend();
        }
    }
    const context = vm.createContext({
        document: {getElementById: element}, window: {}, performance: {now: () => now},
        XMLHttpRequest: Request, setInterval() {}
    });
    const run = script => vm.runInContext(script, context);
    for (const file of ["globals", "labels", "chart", "index"]) {
        run(fs.readFileSync("assets/js/" + file + ".js", "utf8"));
    }
    run(`showCards = () => {};
        globalsInitialization();
        labelsInitialization();
        chart = {data: {datasets: [0, 1, 2].map(() => ({data: [0]}))}, update() {}};
        indexInitialization();`);
    return {run, element, requests, tick(ms) {now += ms; run("tickUptimeSecond()");}};
}

test("labels and chart use field names regardless of JSON order", () => {
    const {requests, element, run} = dashboard();
    requests.usage.finish(200, {storage: 90, ram: 50, processor: 10});
    assert.equal(element("processor-tens").textContent, "1");
    assert.equal(element("storage-tens").textContent, "9");
    assert.equal(run('chart.data.datasets.map(d => d.data[0]).join(",")'), "10,50,90");
});

test("timeouts and errors mark stale readings until each endpoint recovers", () => {
    const {requests, element, tick, run} = dashboard();
    const banner = element("connection-status");
    const sample = {days:"00", hours:"00", minutes:"00", seconds:"10"};
    requests.uptime.finish(200, sample);
    tick(1000);
    assert.equal(element("uptime-seconds").textContent, "11");
    assert.equal(requests.usage.timeout, 5000);
    requests.usage.finish(0, null);
    run("sendUptimeRequest()");
    requests.uptime.finish(503, null);
    tick(90000);
    assert.equal(element("uptime-seconds").textContent, "11");
    assert.equal(banner.hidden, false);
    run("sendUsageRequest()");
    requests.usage.finish(200, {processor:1, ram:2, storage:3});
    assert.equal(banner.hidden, false);
    run("sendUptimeRequest()");
    requests.uptime.finish(200, {...sample, seconds:"20"});
    assert.equal(banner.hidden, true);
    assert.equal(element("uptime-seconds").textContent, "20");
});

test("invalid data does not replace good readings", () => {
    const {requests, element, run} = dashboard();
    requests.usage.finish(200, {processor:42, ram:2, storage:3});
    run("sendUsageRequest()");
    requests.usage.finish(200, {processor:900});
    assert.equal(element("processor-tens").textContent, "4");
    assert.equal(element("connection-status").hidden, false);
});
