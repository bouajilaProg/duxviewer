const video = document.querySelector("#demo-video");
const playButton = document.querySelector(".demo-play");

playButton.hidden = false;
playButton.addEventListener("click", () => {
  playButton.hidden = true;
  video.focus();
  video.play().catch(() => {
    // Native controls remain available if playback fails.
  });
});
video.addEventListener("play", () => {
  playButton.hidden = true;
});

const platform = navigator.userAgentData?.platform || navigator.platform;
const isAndroid = /Android/i.test(navigator.userAgent);
const platformName = /^Win/i.test(platform) ? "windows" :
  /^Linux/i.test(platform) && !isAndroid ? "linux" : null;

if (platformName) {
  const panel = document.querySelector(`[data-platform="${platformName}"]`);
  panel.classList.add("platform-current");
  panel.querySelector(".platform-match").hidden = false;
}
