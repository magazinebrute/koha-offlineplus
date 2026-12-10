<script>
  let { size = 34, dark = false } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 120 120" aria-hidden="true">
  <path d="M14.7 52.7 A64 64 0 0 1 105.3 52.7" fill="none" stroke={dark ? '#5f7596' : '#7d93b2'} stroke-width="10" stroke-linecap="round" stroke-dasharray="2 16" />
  <path d="M28.9 66.9 A44 44 0 0 1 91.1 66.9" fill="none" stroke={dark ? '#b9c8dc' : '#1d4f8f'} stroke-width="10" stroke-linecap="round" />
  <path d="M43 81 A24 24 0 0 1 77 81" fill="none" stroke={dark ? '#ffffff' : '#002f65'} stroke-width="10" stroke-linecap="round" />
  <rect x="56" y="86" width="8" height="24" rx="4" fill={dark ? '#3fd27f' : '#1f9a55'} />
  <rect x="48" y="94" width="24" height="8" rx="4" fill={dark ? '#3fd27f' : '#1f9a55'} />
</svg>
