{
  const find = (selector) => document.querySelector(selector);
  const findAll = (selector) => document.querySelectorAll(selector);
  const trigger = find('[data-toggle]');
  const content = find('#demo-content');
  const status = find('[data-status]');
  const tracks = [
    { title: 'Tiny Satellites', artist: 'Soft Current', position: '38%' },
    { title: 'After the Rain', artist: 'Cloud District', position: '15%' },
    { title: 'Last Light', artist: 'Blue Hour', position: '62%' },
  ];
  const play = find('[data-play]');
  const startTimer = find('[data-timer]');
  const countdown = find('[data-countdown]');
  const shelf = find('#demo-files');
  const fileInput = find('[data-file-input]');
  let trackIndex = 0;
  let playing = true;
  let timerId = null;

  function setDemoOpen(open) {
    trigger.setAttribute('aria-expanded', String(open));
    trigger.querySelector('span').textContent = open ? '⌃' : '⌄';
    content.hidden = !open;
  }

  trigger.addEventListener('click', () => setDemoOpen(content.hidden));
  find('.demo-frame').addEventListener('keydown', (event) => {
    if (event.key !== 'Escape' || content.hidden) return;
    setDemoOpen(false);
    trigger.focus();
  });

  const panels = findAll('[data-panel]');
  for (const panel of panels) {
    panel.addEventListener('click', () => {
      for (const candidate of panels) {
        const selected = candidate === panel;
        candidate.setAttribute('aria-pressed', String(selected));
        document.getElementById(candidate.getAttribute('aria-controls')).hidden = !selected;
      }
      status.textContent = 'Interactive preview';
    });
  }

  function selectTrack(offset) {
    trackIndex = (trackIndex + offset + tracks.length) % tracks.length;
    const track = tracks[trackIndex];
    find('[data-track]').textContent = track.title;
    find('[data-artist]').textContent = track.artist;
    find('.meter').style.setProperty('--progress', track.position);
    status.textContent = `Sample track: ${track.title}`;
  }

  play.addEventListener('click', () => {
    playing = !playing;
    play.textContent = playing ? 'Ⅱ' : '▶';
    play.setAttribute('aria-label', playing ? 'Pause sample playback' : 'Play sample track');
    status.textContent = playing ? 'Sample playback on' : 'Sample playback paused';
  });
  find('[data-previous]').addEventListener('click', () => selectTrack(-1));
  find('[data-next]').addEventListener('click', () => selectTrack(1));

  find('[data-copy]').addEventListener('click', async () => {
    try {
      await navigator.clipboard.writeText('OpenIsland is open source.');
      status.textContent = 'Sample text copied';
    } catch {
      status.textContent = 'Clipboard access is unavailable';
    }
  });

  function stopTimer() {
    clearInterval(timerId);
    timerId = null;
    startTimer.textContent = 'Start';
  }

  startTimer.addEventListener('click', () => {
    if (timerId !== null) {
      stopTimer();
      countdown.textContent = '01:00';
      status.textContent = 'Timer reset';
      return;
    }
    const deadline = Date.now() + 60_000;
    countdown.textContent = '01:00';
    startTimer.textContent = 'Reset';
    status.textContent = 'One-minute timer started';
    timerId = setInterval(() => {
      const seconds = Math.max(0, Math.ceil((deadline - Date.now()) / 1000));
      countdown.textContent = `${String(Math.floor(seconds / 60)).padStart(2, '0')}:${String(seconds % 60).padStart(2, '0')}`;
      if (seconds !== 0) return;
      stopTimer();
      countdown.textContent = 'Done';
      status.textContent = 'Timer complete';
    }, 250);
  });

  function showFile(file) {
    if (!file) return;
    const name = find('[data-file]');
    name.textContent = file.name;
    name.title = file.name;
    status.textContent = 'File added to the demo shelf';
  }

  fileInput.addEventListener('change', () => {
    showFile(fileInput.files[0]);
    fileInput.value = '';
  });
  shelf.addEventListener('dragover', (event) => {
    if (!event.dataTransfer.types.includes('Files')) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = 'copy';
    shelf.classList.add('is-drop-target');
  });
  shelf.addEventListener('dragleave', (event) => {
    if (!shelf.contains(event.relatedTarget)) shelf.classList.remove('is-drop-target');
  });
  shelf.addEventListener('drop', (event) => {
    event.preventDefault();
    shelf.classList.remove('is-drop-target');
    showFile(event.dataTransfer.files[0]);
  });
}
