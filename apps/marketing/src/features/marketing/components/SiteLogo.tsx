/** The brand mark and name, linking home. */
export function SiteLogo() {
  return (
    <a class="rx-logo" href="/" aria-label="Rox, главная">
      <svg
        width="22"
        height="22"
        viewBox="0 0 24 24"
        fill="none"
        aria-hidden="true"
      >
        <path
          d="M2.87 21.13V2.87H16.06a5.07 5.07 0 0 1 0 10.14H2.87M12.78 13.01 21.13 21.13"
          stroke="currentColor"
          stroke-width="3.74"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
      </svg>
      Rox
    </a>
  );
}
