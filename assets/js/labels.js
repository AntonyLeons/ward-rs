
/**
 * Initializes labels span arrays
 */
function labelsInitialization()
{
    processorLabelsArray =
    [
        document.getElementById("processor-hundreds"),
        document.getElementById("processor-tens"),
        document.getElementById("processor-ones")
    ];
    ramLabelsArray =
    [
        document.getElementById("ram-hundreds"),
        document.getElementById("ram-tens"),
        document.getElementById("ram-ones")
    ];
    storageLabelsArray =
    [
        document.getElementById("storage-hundreds"),
        document.getElementById("storage-tens"),
        document.getElementById("storage-ones")
    ];
}

/**
 * Updates labels values
 *
 * @param {*} usageData usage value
 */
function labelsTick(usageData)
{
    formatLabels(processorLabelsArray, usageData.processor);
    formatLabels(ramLabelsArray, usageData.ram);
    formatLabels(storageLabelsArray, usageData.storage);
}

/**
 * Distributes values to spans and changes their color
 *
 * @param {*} labelArray array with domObjects
 * @param {*} usageData usage value to distribute
 */
function formatLabels(labelArray, usageData)
{
    const usageDataString = String(usageData);

    switch (usageDataString.length)
    {
        case 1:
        {
            labelArray[0].textContent = 0;
            labelArray[0].style.color = (html.getAttribute("theme") === "light") ? "rgba(188, 188, 188, 1)" : "rgba(121, 121, 121, 1)";
            labelArray[1].textContent = 0;
            labelArray[1].style.color = (html.getAttribute("theme") === "light") ? "rgba(188, 188, 188, 1)" : "rgba(121, 121, 121, 1)";
            labelArray[2].textContent = usageDataString[0];
            labelArray[2].style.color = (html.getAttribute("theme") === "light") ? "rgba(0, 0, 0, 1)" : "rgba(255, 255, 255, 1)";
            break;
        }
        case 2:
        {
            labelArray[0].textContent = 0;
            labelArray[0].style.color = (html.getAttribute("theme") === "light") ? "rgba(188, 188, 188, 1)" : "rgba(121, 121, 121, 1)";
            labelArray[1].textContent = usageDataString[0];
            labelArray[1].style.color = (html.getAttribute("theme") === "light") ? "rgba(0, 0, 0, 1)" : "rgba(255, 255, 255, 1)";
            labelArray[2].textContent = usageDataString[1];
            labelArray[2].style.color = (html.getAttribute("theme") === "light") ? "rgba(0, 0, 0, 1)" : "rgba(255, 255, 255, 1)";
            break;
        }
        default:
        {
            labelArray[0].textContent = usageDataString[0];
            labelArray[0].style.color = (html.getAttribute("theme") === "light") ? "rgba(0, 0, 0, 1)" : "rgba(255, 255, 255, 1)";
            labelArray[1].textContent = usageDataString[1];
            labelArray[1].style.color = (html.getAttribute("theme") === "light") ? "rgba(0, 0, 0, 1)" : "rgba(255, 255, 255, 1)";
            labelArray[2].textContent = usageDataString[2];
            labelArray[2].style.color = (html.getAttribute("theme") === "light") ? "rgba(0, 0, 0, 1)" : "rgba(255, 255, 255, 1)";
        }
    }
}