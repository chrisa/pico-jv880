use jv880_bus::{Command, PcmLink, Reply, CYCLES_PER_STEP};
use jv880_h8::H8;
use jv880_pcm::LocalPcm;

#[test]
fn controller_reset_and_frames_drive_local_pcm() {
    // A zero ROM supplies a reset vector and NOP instructions without ROM assets.
    let rom1 = [0; 0x8000];
    let rom2 = [0; 0x40000];
    let waves = [0; 256];
    let mut bus = LocalPcm::new(&waves);
    bus.pcm.state.irq_assert = 1;
    bus.pcm.state.ram1[0][0] = 42;
    bus.pcm.checksum = 123;
    {
        let mut h8 = H8::new(&rom1, &rom2);
        h8.attach_pcm_link(&mut bus);
        h8.reset(&[0; 0x8000]);
        assert_eq!(h8.ga_int[5], 0);
        assert_eq!(h8.pcm_checksum(), 0);
        h8.run_frames(128, 12);
        assert_eq!(h8.frames, 128);
        assert_eq!(h8.traps, 0);
    }
    assert_eq!(bus.pcm.frames, 128);
    assert_eq!(bus.pcm.state.cycles, 64 * CYCLES_PER_STEP);
    assert_eq!(bus.pcm.state.ram1[0][0], 0);
    assert!(!bus.pcm.irq());
    assert_eq!(bus.pcm.output, [0; 2]);
}

#[test]
fn mapped_registers_and_irq_acknowledgement_cross_the_bus() {
    let waves = [0; 256];
    let mut bus = LocalPcm::new(&waves);
    bus.pcm.state.irq_assert = 1;
    bus.pcm.state.irq_channel = 7;
    {
        let mut h8 = H8::new(&[], &[]);
        h8.attach_pcm_link(&mut bus);
        // Gate-array IRQ enable register: bit 4 enables line 5.
        h8.MCU_Write(0xf402, 0x10);
        assert_eq!(h8.MCU_Read(0xf03c), 7);
        assert_eq!(h8.ga_int[5], 1);
        assert_eq!(h8.MCU_Read(0xf402), 5);
        // A repeated high reply must not manufacture a second rising edge.
        assert_eq!(h8.MCU_Read(0xf03c), 7);
        assert_eq!(h8.MCU_Read(0xf402), 0);
        assert_eq!(h8.MCU_Read(0xf03e), 7);
        assert_eq!(h8.ga_int[5], 0);

        // RAM2 pitch commit and the independent read latch.
        h8.MCU_Write(0xf03e, 3);
        h8.MCU_Write(0xf010, 0x12);
        h8.MCU_Write(0xf011, 0x34);
        h8.MCU_Read(0xf010);
        assert_eq!(h8.MCU_Read(0xf03a), 0x12);
        assert_eq!(h8.MCU_Read(0xf03b), 0x34);
    }
    assert_eq!(bus.pcm.state.ram2[3][0], 0x1234);
    assert!(!bus.pcm.irq());
}

#[test]
fn controller_timestamps_register_access_and_catch_up_steps() {
    #[derive(Default)]
    struct Bus(Vec<(Command, u64)>);
    impl PcmLink for Bus {
        fn exchange(&mut self, _: Command) -> Reply {
            panic!("controller must use timestamped exchanges")
        }
        fn exchange_at(&mut self, command: Command, cycle: u64) -> Reply {
            self.0.push((command, cycle));
            Reply {
                data: 0,
                irq: false,
            }
        }
    }
    let mut bus = Bus::default();
    {
        let mut h8 = H8::new(&[], &[]);
        h8.attach_pcm_link(&mut bus);
        // Sleep lets the scheduler advance without fetching instructions.
        h8.mcu.sleep = 1;
        h8.mcu.cycles = 1300;
        h8.pcm_command(Command::Write(2, 42));
        h8.run_frames(6, 12);
        assert_eq!(h8.frames, 6);
    }
    assert_eq!(bus.0[0], (Command::Write(2, 42), 1300));
    assert_eq!(&bus.0[1..], &[(Command::Step, 1312); 3]);
}
