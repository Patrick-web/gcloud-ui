// Names the visitor's system on the first button. Without scripts it says "Download".
const system = /Mac/.test(navigator.platform) ? "Mac" : /Win/.test(navigator.platform) ? "Windows" : /Linux/.test(navigator.userAgent) && !/Android/.test(navigator.userAgent) ? "Linux" : "";
if (system) document.getElementById("get").textContent = `Download for ${system}`;
