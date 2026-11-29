// Anchor the top-layer popover above its trigger on WebKit versions without CSS anchors.
const trigger = document.getElementById("notebook-switcher");
const menu = document.getElementById("notebook-switcher-menu");
const sidebar = trigger.closest(".notebook-sidebar");
const workspace = trigger.closest(".workspace");
const listeners = new AbortController();
const options = { signal: listeners.signal };

function position() {
    const { top, left, width } = trigger.getBoundingClientRect();
    menu.style.top = `${top}px`;
    menu.style.left = `${left}px`;
    menu.style.width = `${width}px`;
    menu.style.maxHeight = `min(22rem, ${top}px)`;
}

function sync() {
    if (!menu.matches(":popover-open")) return;
    if (trigger.disabled || trigger.closest("[inert]")) {
        menu.hidePopover();
    } else {
        position();
    }
}

function dismiss() {
    if (menu.matches(":popover-open")) menu.hidePopover();
}

menu.addEventListener("beforetoggle", event => {
    if (event.newState === "open") position();
}, options);
window.addEventListener("resize", dismiss, options);
window.visualViewport?.addEventListener("resize", dismiss, options);

const resized = new ResizeObserver(sync);
resized.observe(sidebar);
resized.observe(trigger);
const changed = new MutationObserver(sync);
changed.observe(trigger, { attributeFilter: ["disabled"] });
changed.observe(sidebar.parentElement, { attributeFilter: ["inert"] });
changed.observe(workspace, { attributeFilter: ["inert"] });

try {
    await dioxus.recv();
} finally {
    listeners.abort();
    resized.disconnect();
    changed.disconnect();
}
