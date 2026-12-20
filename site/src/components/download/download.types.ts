export interface Installer {
  title: string;
  name: string;
  command: string;
}

export interface Platform {
  name: string;
  target: string;
  firstLaunch: string;
}
