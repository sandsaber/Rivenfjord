// The Markdown links and side-by-side views work without scripting.
(() => {
  const gallery = document.querySelector(".rf-catalogue");
  if (gallery) {
    const cards = Array.from(gallery.querySelectorAll("li"));
    const category = card => card.querySelector("em").textContent;
    const filters = document.createElement("div");
    filters.className = "rf-buttons";
    filters.setAttribute("role", "group");
    filters.setAttribute("aria-label", "Filter demos");
    for (const name of ["All", ...new Set(cards.map(category))]) {
      const button = document.createElement("button");
      button.type = "button";
      button.textContent = name;
      button.setAttribute("aria-pressed", String(name === "All"));
      button.addEventListener("click", () => {
        for (const item of filters.children)
          item.setAttribute("aria-pressed", String(item === button));
        for (const card of cards)
          card.hidden = name !== "All" && category(card) !== name;
      });
      filters.append(button);
    }
    gallery.before(filters);
  }

  const reel = document.querySelector(".rf-reel");
  if (reel) {
    const chapters = document.createElement("div");
    chapters.className = "rf-buttons";
    chapters.setAttribute("role", "group");
    chapters.setAttribute("aria-label", "Play from chapter");
    for (const [seconds, title] of [[0, "Fortress"], [5.2, "Mine"], [8.7, "Ore"],
                                    [15.2, "Lake"], [20.8, "Cart"], [24, "Cascade"]]) {
      const button = document.createElement("button");
      button.type = "button";
      button.textContent = "0:" + String(Math.floor(seconds)).padStart(2, "0") + "  " + title;
      button.addEventListener("click", () => {
        reel.currentTime = seconds;
        reel.play().catch(() => reel.focus());
      });
      chapters.append(button);
    }
    reel.after(chapters);
  }

  for (const pair of document.querySelectorAll(".rf-compare")) {
    const images = pair.querySelectorAll("img");
    if (images.length !== 2) continue;
    const view = document.createElement("div");
    view.className = "rf-wipe";
    view.append(...Array.from(images, img => img.cloneNode()));
    const slider = document.createElement("input");
    slider.type = "range";
    slider.setAttribute("aria-label", "Reveal the carved arch");
    const update = () => {
      view.style.setProperty("--split", slider.value + "%");
      slider.setAttribute("aria-valuetext", slider.value + "% after carving");
    };
    slider.addEventListener("input", update);
    update();
    const caption = document.createElement("small");
    caption.textContent = "Move the slider from the untouched bank to the finished arch.";
    pair.replaceChildren(view, slider, caption);
  }
})();
