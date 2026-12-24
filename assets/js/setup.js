"use strict";

/**
 * Initializes dom objects
 */
function setupInitialization()
{

    let lightTheme = document.getElementById("light-theme");
    let darkTheme = document.getElementById("dark-theme");
    let submit = document.getElementById("submit");

    lightThemeSquare = document.getElementById("light-theme-square");
    darkThemeSquare = document.getElementById("dark-theme-square");

    serverName = document.getElementById("server-name");
    // Match Rust's Unicode character count, including names containing emoji.
    serverName.addEventListener("input", () => {
        if ([...serverName.value].length > 32)
            serverName.value = [...serverName.value].slice(0, 32).join("");
    });
    port = document.getElementById("port");
    enableFog = document.getElementById("fog-toggle");
    backgroundColor = document.getElementById("color-selector");

    setupXHR = new XMLHttpRequest();

    lightTheme.addEventListener("click", function(event) {changeTheme(event.target || event.srcElement)});
    darkTheme.addEventListener("click", function(event) {changeTheme(event.target || event.srcElement)});
    submit.addEventListener("click", () => sendSetupRequest(submit));
    enableFog.addEventListener("change", function(event) {toggleFog()});
    backgroundColor.addEventListener("input", function(event) {changeBackgroundColor()});
}

/**
 * Changes theme
 */
function changeTheme(element)
{
    if (String(element.id) == "light-theme")
    {
        html.setAttribute("theme", "light");

        lightThemeSquare.style.animation = "fade-in-square 0.5s forwards";
        darkThemeSquare.style.animation = "fade-out-square 0.5s forwards";

        background?.setOptions
        ({
            highlightColor: 0xCAC7E8,
            midtoneColor: 0xBBB7ED,
            lowlightColor: 0xE4E3EF,
            baseColor: 0xE4E3EF
        });
    }
    else
    {
        html.setAttribute("theme", "dark");

        darkThemeSquare.style.visibility = "visible";

        lightThemeSquare.style.animation = "fade-out-square 0.5s forwards";
        darkThemeSquare.style.animation = "fade-in-square 0.5s forwards";

        background?.setOptions
        ({
            highlightColor: 0x797979,
            midtoneColor: 0xFFFFFF,
            lowlightColor: 0xBCBCBC,
            baseColor: 0xBCBCBC
        });
    }
    let color = html.getAttribute("theme") == "light" ? "#e5e5e5" : "#303030";
    html.setAttribute("backgroundColor", color);
    backgroundColor.value = color;
    document.body.style.backgroundColor = color;
}



/**
 * Sends settings request
 */
async function sendSetupRequest(submit)
{
    const data = {
        serverName: serverName.value.trim(),
        theme: html.getAttribute("theme"),
        port: Number(port.value),
        enableFog: enableFog.checked,
        backgroundColor: backgroundColor.value
    };
    if (!data.serverName || [...data.serverName].length > 32)
        return Swal.fire({icon: "error", title: "Enter a server name of 1–32 characters"});
    if (!Number.isInteger(data.port) || data.port < 1024 || data.port > 65535)
        return Swal.fire({icon: "error", title: "Enter a port from 1024 to 65535"});

    const code = await Swal.fire({
        title: "One-time setup code",
        input: "password",
        inputLabel: "Paste the code printed in the Ward server terminal.",
        showCancelButton: true,
        confirmButtonText: "Save settings"
    });
    if (!code.isConfirmed) return;
    if (!/^[a-f0-9]{32}$/.test(code.value.trim()))
        return Swal.fire({icon: "error", title: "Check the setup code"});

    submit.disabled = true;
    submit.value = "SAVING…";
    setupXHR.open("POST", "/api/setup");
    setupXHR.timeout = 10000;
    setupXHR.responseType = "json";
    setupXHR.setRequestHeader("Content-Type", "application/json");
    setupXHR.setRequestHeader("X-Ward-Setup-Code", code.value.trim());
    setupXHR.onloadend = async () => {
        if (setupXHR.status === 200 || setupXHR.status === 409) {
            if (setupXHR.status === 200 && data.port !== Number(port.defaultValue)) {
                const destination = new URL(window.location.href);
                destination.port = data.port;
                await Swal.fire({
                    title: "Restart Ward to change ports",
                    text: "The current address works until restart. After restart, open " + destination.origin +
                        " for direct access. Update any proxy or container mapping as needed.",
                    confirmButtonText: "Open dashboard"
                });
            }
            window.location.assign("/");
            return;
        }
        submit.disabled = false;
        submit.value = "LAUNCH";
        const status = setupXHR.status;
        Swal.fire({
            icon: "error",
            title: !status ? "Connection failed" : status >= 500 ? "Server error" :
                status === 403 ? "Invalid setup code" : "Check your settings",
            text: setupXHR.response?.message || "Could not save settings. Please try again."
        });
    };
    setupXHR.send(JSON.stringify(data));
}

/**
 * Toggles fog
 */
function toggleFog()
{
    html.setAttribute("enableFog", String(enableFog.checked));
    backgroundInitialization();
    backgroundColor.disabled = enableFog.checked;
}

/**
 * Change background color
 */
function changeBackgroundColor()
{
    html.setAttribute("backgroundColor", backgroundColor.value);
    document.body.style.backgroundColor = backgroundColor.value;
}
