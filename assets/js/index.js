/**
 * Initializes uptime, labels and chart values
 */
let uptimeTotalSeconds;

function indexInitialization()
{
    if (window.__wardIndexInitialized)
    {
        return;
    }
    window.__wardIndexInitialized = true;

    showCards();

    currentClockSpeed = document.getElementById("currentClockSpeed");
    currentProcCount = document.getElementById("currentProcCount");
    currentTotalStorage = document.getElementById("currentTotalStorage");
    currentDiskCount = document.getElementById("currentDiskCount");

    cloudLeft = document.getElementById("cloud-left");
    cloudRight = document.getElementById("cloud-right");

    days = document.getElementById("uptime-days");
    hours = document.getElementById("uptime-hours");
    minutes = document.getElementById("uptime-minutes");
    seconds = document.getElementById("uptime-seconds");

    usageXHR = new XMLHttpRequest();
    infoXHR = new XMLHttpRequest();
    uptimeXHR = new XMLHttpRequest();

    sendUsageRequest();
    sendInfoRequest();
    sendUptimeRequest();

    setInterval(sendUsageRequest, 1000);
    setInterval(tickUptimeSecond, 1000);
    setInterval(sendUptimeRequest, 30000);
    setInterval(sendInfoRequest, 10000);
}

/**
 * Changes cards opacity with random sequence
 */
function showCards()
{
    const cards = document.getElementsByClassName("card");
    const versionLabel = document.getElementById("project-version");

    const randomSequenceArray = getRandomSequenceArray();

    for (let i = 0; i < cards.length; i++)
    {
        setTimeout(()=> 
        {
            cards[randomSequenceArray[i]].style.opacity = "1";

            if (randomSequenceArray[i] === 4)
            {
                versionLabel.style.opacity = "1";
            }
        }, prefersReducedMotion() ? 0 : 70 * i);
    }
}

/**
 * Generates random sequence
 */
function getRandomSequenceArray()
{
    const buffer = [];

    while (buffer.length < 5)
    {
        const randomNumber = Math.floor(Math.random() * 5);

        if ((buffer.indexOf(randomNumber) === -1))
        {
            buffer.push(randomNumber);
        }
    }

    return buffer;
}

const failedPolls = new Set();
let uptimeSampleTime;

function updateStatus(endpoint, failed)
{
    if (failed) failedPolls.add(endpoint);
    else failedPolls.delete(endpoint);
    const banner = document.getElementById("connection-status");
    banner.hidden = failedPolls.size === 0;
    banner.textContent = banner.hidden ? "" :
        "Updates interrupted. Last known values shown for " + [...failedPolls].join(", ") + ". Retrying…";
}

function poll(xhr, endpoint, apply)
{
    if (xhr.readyState !== 0 && xhr.readyState !== 4) return;
    xhr.open("GET", "/api/" + endpoint);
    xhr.timeout = 5000;
    xhr.responseType = "json";
    xhr.onloadend = () => {
        try {
            if (xhr.status !== 200 || !xhr.response) throw new Error("Missing reading");
            apply(xhr.response);
            updateStatus(endpoint, false);
        } catch {
            updateStatus(endpoint, true);
        }
    };
    xhr.send();
}

function sendUsageRequest()
{
    poll(usageXHR, "usage", data => {
        const values = [data.processor, data.ram, data.storage];
        if (!values.every(v => Number.isInteger(v) && v >= 0 && v <= 100))
            throw new Error("Invalid usage");
        labelsTick(data);
        chartTick(data);
    });
}

function sendInfoRequest()
{
    poll(infoXHR, "info", data => {
        const fields = [data.processor.clockSpeed, data.machine.procCount,
            data.storage.total, data.storage.diskCount];
        if (!fields.every(v => typeof v === "string")) throw new Error("Invalid info");
        [currentClockSpeed, currentProcCount, currentTotalStorage, currentDiskCount]
            .forEach((element, i) => element.textContent = fields[i]);
    });
}

function sendUptimeRequest()
{
    poll(uptimeXHR, "uptime", data => {
        const parts = [data.days, data.hours, data.minutes, data.seconds];
        if (!parts.every(v => /^\d+$/.test(v))) throw new Error("Invalid uptime");
        const [d, h, m, s] = parts.map(Number);
        uptimeTotalSeconds = ((d * 24 + h) * 60 + m) * 60 + s;
        uptimeSampleTime = performance.now();
        renderUptime();
    });
}

function tickUptimeSecond()
{
    if (uptimeTotalSeconds === undefined || failedPolls.size) return;
    if (performance.now() - uptimeSampleTime > 36000) {
        updateStatus("uptime", true);
        return;
    }
    renderUptime();
}

function renderUptime()
{
    if (uptimeTotalSeconds === undefined)
    {
        return;
    }

    const pad2 = (n) => String(n).padStart(2, "0");

    const total = uptimeTotalSeconds + Math.floor((performance.now() - uptimeSampleTime) / 1000);
    const d = Math.floor(total / 86400);
    const h = Math.floor((total % 86400) / 3600);
    const m = Math.floor((total % 3600) / 60);
    const s = Math.floor(total % 60);

    days.textContent = pad2(d);
    hours.textContent = pad2(h);
    minutes.textContent = pad2(m);
    seconds.textContent = pad2(s);
}
